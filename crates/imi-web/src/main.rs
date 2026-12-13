//! # imi-web — Full Web UI and REST API for imi-core
//!
//! Serves a static single-page frontend (embedded at compile time) and a REST
//! API for modules, profiles, scans, progress, reports, and doctor checks.

use anyhow::Result;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Request, State};
use axum::http::header;
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use clap::Parser;
use imi_kernel::{discover_modules, run_scan_with_progress_cancellable, ScanEvent, ScanReport};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast;

const INDEX_HTML: &str = include_str!("../static/index.html");
const APP_JS: &str = include_str!("../static/app.js");
const STYLE_CSS: &str = include_str!("../static/style.css");

#[derive(Parser)]
#[command(name = "imi-web", about = "Web UI for imi-core")]
struct Args {
    #[arg(long, default_value = "127.0.0.1:8080")]
    bind: std::net::SocketAddr,
    /// Modules directory (default: bundled web-data next to the binary)
    #[arg(long)]
    modules_dir: Option<PathBuf>,
    /// Profiles directory (default: bundled web-data next to the binary)
    #[arg(long)]
    profiles_dir: Option<PathBuf>,
    /// Reports directory (default: bundled web-data next to the binary)
    #[arg(long)]
    reports_dir: Option<PathBuf>,
    /// Registry modules directory (default: --modules-dir)
    #[arg(long)]
    registry_dir: Option<PathBuf>,
    /// Require `Authorization: Bearer <token>` on every request.
    #[arg(long)]
    token: Option<String>,
}

#[derive(Clone)]
struct AppState {
    modules_dir: Arc<RwLock<PathBuf>>,
    profiles_dir: Arc<RwLock<PathBuf>>,
    reports_dir: Arc<RwLock<PathBuf>>,
    registry_dir: Arc<RwLock<PathBuf>>,
    job: Arc<RwLock<Option<Job>>>,
    events: broadcast::Sender<ScanEvent>,
    cancel: Arc<AtomicBool>,
    reports: Arc<RwLock<HashMap<String, ScanReport>>>,
}

impl Default for AppState {
    fn default() -> Self {
        let (events, _) = broadcast::channel(64);
        Self {
            modules_dir: Arc::new(RwLock::new(PathBuf::new())),
            profiles_dir: Arc::new(RwLock::new(PathBuf::new())),
            reports_dir: Arc::new(RwLock::new(PathBuf::new())),
            registry_dir: Arc::new(RwLock::new(PathBuf::new())),
            job: Arc::new(RwLock::new(None)),
            events,
            cancel: Arc::new(AtomicBool::new(false)),
            reports: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

#[derive(Clone, Serialize)]
struct Job {
    id: String,
    running: bool,
    profile: String,
    target: Option<String>,
    current_module: Option<String>,
    completed: usize,
    total: usize,
    findings: usize,
    error: Option<String>,
    report_id: Option<String>,
    started_at_ms: u128,
    #[serde(skip_serializing_if = "Option::is_none")]
    finished_at_ms: Option<u128>,
}

#[derive(Serialize)]
struct ApiResponse<T> {
    ok: bool,
    data: T,
}

#[derive(Serialize)]
struct ApiError {
    ok: bool,
    error: String,
}

#[derive(Serialize)]
struct ModuleInfo {
    id: String,
    version: String,
    name: String,
    description: String,
    module_type: String,
    language: String,
    category: String,
    entrypoint: String,
    tags: Vec<String>,
}

#[derive(Serialize)]
struct ProfileInfo {
    name: String,
    path: String,
    role: String,
    description: String,
    modules: usize,
    module_list: Vec<ProfileModule>,
}

#[derive(Serialize, Clone)]
struct ProfileModule {
    id: String,
    module_type: String,
    enabled: bool,
}

#[derive(Serialize)]
struct StoreEntry {
    id: String,
    category: String,
    module_type: String,
    version: String,
    language: String,
    description: String,
    installed: bool,
}

#[derive(Deserialize)]
struct StoreAction {
    id: String,
}

#[derive(Deserialize)]
struct ScanRequest {
    profile: String,
    #[serde(default)]
    target: Option<String>,
    #[serde(default)]
    flag_regex: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let exe_dir = std::env::current_exe()?
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default();
    let web_data = exe_dir.join("web-data");
    let bundled = |name: &str| web_data.join(name);

    let modules_dir = args.modules_dir.unwrap_or_else(|| bundled("modules"));
    let profiles_dir = args.profiles_dir.unwrap_or_else(|| bundled("profiles"));
    let reports_dir = args.reports_dir.unwrap_or_else(|| bundled("reports"));
    let registry_dir = args
        .registry_dir
        .clone()
        .unwrap_or_else(|| modules_dir.clone());

    let _ = std::fs::create_dir_all(&reports_dir);

    // Reload previously saved reports so they survive restarts.
    let mut saved = HashMap::new();
    if let Ok(entries) = std::fs::read_dir(&reports_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map(|e| e == "json").unwrap_or(false) {
                if let (Some(stem), Ok(content)) = (
                    path.file_stem().map(|s| s.to_string_lossy().to_string()),
                    std::fs::read_to_string(&path),
                ) {
                    if let Ok(report) = serde_json::from_str::<ScanReport>(&content) {
                        saved.insert(stem, report);
                    }
                }
            }
        }
    }

    let (event_tx, _) = broadcast::channel::<ScanEvent>(64);

    let state = AppState {
        modules_dir: Arc::new(RwLock::new(modules_dir.clone())),
        profiles_dir: Arc::new(RwLock::new(profiles_dir.clone())),
        reports_dir: Arc::new(RwLock::new(reports_dir.clone())),
        registry_dir: Arc::new(RwLock::new(registry_dir.clone())),
        job: Arc::new(RwLock::new(None)),
        events: event_tx.clone(),
        cancel: Arc::new(AtomicBool::new(false)),
        reports: Arc::new(RwLock::new(saved)),
    };

    let app = Router::new()
        .route("/", get(index))
        .route("/app.js", get(app_js))
        .route("/style.css", get(style_css))
        .route("/api/health", get(health))
        .route("/api/modules", get(modules_handler))
        .route("/api/profiles", get(profiles_handler))
        .route("/api/scan", post(start_scan))
        .route("/api/scan/status", get(scan_status))
        .route("/api/reports", get(list_reports))
        .route("/api/reports/:id", get(get_report))
        .route("/api/doctor/:id", post(doctor_handler))
        .route("/ws/scan", get(ws_handler))
        .route("/api/paths", get(paths_handler))
        .route("/api/scan/cancel", post(cancel_scan))
        .route("/api/profiles/:name", get(profile_detail_handler))
        .route("/api/store", get(store_handler))
        .route("/api/store/install", post(store_install))
        .route("/api/store/remove", post(store_remove))
        .layer(middleware::from_fn_with_state(args.token.clone(), auth))
        .with_state(state);

    println!("imi-core web UI");
    println!("  modules:  {}", modules_dir.display());
    println!("  profiles: {}", profiles_dir.display());
    println!("  reports:  {}", reports_dir.display());
    println!("  registry: {}", registry_dir.display());
    println!("  listening at http://{}", args.bind);
    let listener = tokio::net::TcpListener::bind(args.bind).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

/// Optional bearer-token authentication for non-local deployments.
async fn auth(State(token): State<Option<String>>, req: Request, next: Next) -> Response {
    let Some(expected) = token else {
        return next.run(req).await;
    };
    let authorized = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(|v| v == format!("Bearer {expected}"))
        .unwrap_or(false);
    if authorized {
        next.run(req).await
    } else {
        (
            axum::http::StatusCode::UNAUTHORIZED,
            Json(ApiError {
                ok: false,
                error: "bearer token required".to_string(),
            }),
        )
            .into_response()
    }
}

// --- Static assets ---

async fn index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

async fn app_js() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        APP_JS,
    )
}

async fn style_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        STYLE_CSS,
    )
}

// --- API ---

/// WebSocket endpoint streaming live ScanEvents to the browser.
async fn ws_handler(State(state): State<AppState>, ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.on_upgrade(move |socket| stream_events(socket, state.events.subscribe()))
}

async fn stream_events(mut socket: WebSocket, mut rx: broadcast::Receiver<ScanEvent>) {
    let _ = socket
        .send(Message::Text(r#"{"type":"connected"}"#.to_string()))
        .await;
    loop {
        match rx.recv().await {
            Ok(event) => {
                let text = serde_json::to_string(&event).unwrap_or_default();
                if socket.send(Message::Text(text)).await.is_err() {
                    break;
                }
            }
            Err(broadcast::error::RecvError::Closed) => break,
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
        }
    }
}

async fn paths_handler(State(state): State<AppState>) -> Json<ApiResponse<serde_json::Value>> {
    let paths = serde_json::json!({
        "modules": state.modules_dir.read().unwrap().to_string_lossy(),
        "profiles": state.profiles_dir.read().unwrap().to_string_lossy(),
        "reports": state.reports_dir.read().unwrap().to_string_lossy(),
        "registry": state.registry_dir.read().unwrap().to_string_lossy(),
    });
    Json(ApiResponse {
        ok: true,
        data: paths,
    })
}

async fn store_handler(State(state): State<AppState>) -> impl IntoResponse {
    let registry_dir = state.registry_dir.read().unwrap().clone();
    let modules_dir = state.modules_dir.read().unwrap().clone();
    let index = match imi_kernel::registry_index::RegistryIndex::from_modules_dir(&registry_dir) {
        Ok(index) => index,
        Err(e) => {
            return (
                axum::http::StatusCode::OK,
                Json(ApiError {
                    ok: false,
                    error: format!(
                        "registry index unavailable at {}: {e}",
                        registry_dir.display()
                    ),
                }),
            )
                .into_response()
        }
    };
    let installed: Vec<String> = discover_modules(&modules_dir)
        .unwrap_or_default()
        .into_iter()
        .map(|m| m.manifest.id)
        .collect();

    let data: Vec<StoreEntry> = index
        .modules
        .into_iter()
        .map(|e| StoreEntry {
            installed: installed.contains(&e.id),
            id: e.id,
            category: e.category,
            module_type: e.module_type,
            version: e.version,
            language: e.language,
            description: e.description,
        })
        .collect();
    (
        axum::http::StatusCode::OK,
        Json(ApiResponse { ok: true, data }),
    )
        .into_response()
}

async fn store_install(
    State(state): State<AppState>,
    Json(req): Json<StoreAction>,
) -> impl IntoResponse {
    let registry_dir = state.registry_dir.read().unwrap().clone();
    let modules_dir = state.modules_dir.read().unwrap().clone();
    match imi_installer::install_from_registry(&registry_dir, &modules_dir, &req.id) {
        Ok(_) => (
            axum::http::StatusCode::OK,
            Json(ApiResponse {
                ok: true,
                data: format!("installed {}", req.id),
            }),
        )
            .into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(ApiError {
                ok: false,
                error: e.to_string(),
            }),
        )
            .into_response(),
    }
}

async fn store_remove(
    State(state): State<AppState>,
    Json(req): Json<StoreAction>,
) -> impl IntoResponse {
    let modules_dir = state.modules_dir.read().unwrap().clone();
    match imi_installer::remove(&modules_dir, &req.id) {
        Ok(_) => (
            axum::http::StatusCode::OK,
            Json(ApiResponse {
                ok: true,
                data: format!("removed {}", req.id),
            }),
        )
            .into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(ApiError {
                ok: false,
                error: e.to_string(),
            }),
        )
            .into_response(),
    }
}

async fn health() -> Json<ApiResponse<&'static str>> {
    Json(ApiResponse {
        ok: true,
        data: "healthy",
    })
}

async fn modules_handler(State(state): State<AppState>) -> Json<ApiResponse<Vec<ModuleInfo>>> {
    let dir = state.modules_dir.read().unwrap().clone();
    let modules = discover_modules(&dir).unwrap_or_default();
    let data = modules
        .into_iter()
        .map(|m| ModuleInfo {
            id: m.manifest.id.clone(),
            version: m.manifest.version.clone(),
            name: m.manifest.name.clone(),
            description: m.manifest.description.clone(),
            module_type: format!("{:?}", m.manifest.module_type).to_lowercase(),
            language: m.manifest.language.clone(),
            category: m.manifest.category.clone().unwrap_or_default(),
            entrypoint: m.manifest.entrypoint.clone(),
            tags: m.manifest.tags.clone(),
        })
        .collect();
    Json(ApiResponse { ok: true, data })
}

async fn profiles_handler(State(state): State<AppState>) -> Json<ApiResponse<Vec<ProfileInfo>>> {
    let dir = state.profiles_dir.read().unwrap().clone();
    let data = load_profiles(&dir);
    Json(ApiResponse { ok: true, data })
}

fn load_profiles(dir: &std::path::Path) -> Vec<ProfileInfo> {
    let mut data = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map(|e| e == "toml").unwrap_or(false) {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    let profile: imi_kernel::Profile = toml::from_str(&content).unwrap_or_default();
                    let value: toml::Value =
                        toml::from_str(&content).unwrap_or(toml::Value::Boolean(false));
                    let description = value
                        .get("description")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| match profile.target_role.as_str() {
                            "desktop" => "Local Linux desktop baseline audit".to_string(),
                            "server" => "Local Linux server baseline audit".to_string(),
                            "investigator" => "Forensic and reconnaissance bridges".to_string(),
                            other if !other.is_empty() => format!("{other} baseline profile"),
                            _ => "Security audit profile".to_string(),
                        });
                    let module_list: Vec<ProfileModule> = profile
                        .modules
                        .iter()
                        .map(|(id, cfg)| ProfileModule {
                            id: id.clone(),
                            module_type: "module".to_string(),
                            enabled: cfg.enabled,
                        })
                        .collect();
                    data.push(ProfileInfo {
                        name: if profile.profile.is_empty() {
                            path.file_stem()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string()
                        } else {
                            profile.profile.clone()
                        },
                        path: path.to_string_lossy().to_string(),
                        role: profile.target_role.clone(),
                        description,
                        modules: module_list.len(),
                        module_list,
                    });
                }
            }
        }
    }
    data.sort_by(|a, b| a.name.cmp(&b.name));
    data
}

async fn cancel_scan(State(state): State<AppState>) -> Json<ApiResponse<&'static str>> {
    state.cancel.store(true, Ordering::SeqCst);
    Json(ApiResponse {
        ok: true,
        data: "cancel requested",
    })
}

async fn profile_detail_handler(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    let dir = state.profiles_dir.read().unwrap().clone();
    match load_profiles(&dir).into_iter().find(|p| p.name == name) {
        Some(profile) => (
            axum::http::StatusCode::OK,
            Json(ApiResponse {
                ok: true,
                data: profile,
            }),
        )
            .into_response(),
        None => (
            axum::http::StatusCode::NOT_FOUND,
            Json(ApiError {
                ok: false,
                error: "profile not found".to_string(),
            }),
        )
            .into_response(),
    }
}

async fn start_scan(
    State(state): State<AppState>,
    Json(req): Json<ScanRequest>,
) -> Json<ApiResponse<String>> {
    let profiles_dir = state.profiles_dir.read().unwrap().clone();
    let candidate = PathBuf::from(&req.profile);
    let profile_path = if candidate.exists() {
        candidate
    } else {
        let with_ext = profiles_dir.join(format!("{}.toml", req.profile));
        if with_ext.exists() {
            with_ext
        } else {
            profiles_dir.join(&req.profile)
        }
    };

    if !profile_path.exists() {
        return Json(ApiResponse {
            ok: false,
            data: format!("profile not found: {}", profile_path.display()),
        });
    }

    let id = now_ms().to_string();
    let job = Job {
        id: id.clone(),
        running: true,
        profile: req.profile.clone(),
        target: req.target.clone(),
        current_module: None,
        completed: 0,
        total: 0,
        findings: 0,
        error: None,
        report_id: None,
        started_at_ms: now_ms(),
        finished_at_ms: None,
    };
    *state.job.write().unwrap() = Some(job);
    state.cancel.store(false, Ordering::SeqCst);

    let state2 = state.clone();
    let profile_name = req.profile.clone();
    let modules_dir = state.modules_dir.read().unwrap().clone();
    let reports_dir = state.reports_dir.read().unwrap().clone();
    let target = req.target.clone();
    let flag_regex = req.flag_regex.clone();
    let job_id = id.clone();

    tokio::task::spawn_blocking(move || {
        let result = run_scan_with_progress_cancellable(
            imi_kernel::ScanOptions {
                profile_path: &profile_path,
                modules_dir: &modules_dir,
                target: target.as_deref(),
                flag_regex: flag_regex.as_deref(),
                audit_log_path: None,
            },
            |event| {
                // Broadcast to all connected WebSocket clients.
                let _ = state2.events.send(event.clone());
                let mut guard = state2.job.write().unwrap();
                if let Some(job) = guard.as_mut() {
                    match event {
                        ScanEvent::ScanStarted { total_modules, .. } => {
                            job.total = total_modules;
                        }
                        ScanEvent::ModuleStarted {
                            module_id, total, ..
                        } => {
                            job.current_module = Some(module_id);
                            job.total = total;
                        }
                        ScanEvent::ModuleFinished {
                            findings, errors, ..
                        } => {
                            job.completed += 1;
                            job.findings += findings;
                            if errors > 0 {
                                job.error = Some(format!("{} module error(s) so far", errors));
                            }
                        }
                        ScanEvent::ScanFinished { .. } => {
                            job.current_module = None;
                        }
                    }
                }
            },
            || state2.cancel.load(Ordering::SeqCst),
        );

        match result {
            Ok(report) => {
                let report_id = format!("report-{}", job_id);
                let text = serde_json::to_string_pretty(&report).unwrap_or_default();
                let _ = std::fs::write(reports_dir.join(format!("{}.json", report_id)), &text);

                {
                    let mut reports = state2.reports.write().unwrap();
                    reports.insert(report_id.clone(), report);
                }
                {
                    let mut guard = state2.job.write().unwrap();
                    if let Some(job) = guard.as_mut() {
                        job.running = false;
                        job.report_id = Some(report_id.clone());
                        job.finished_at_ms = Some(now_ms());
                        if state2.cancel.load(Ordering::SeqCst) {
                            job.error = Some("scan cancelled by user".to_string());
                        }
                    }
                }
            }
            Err(e) => {
                let mut guard = state2.job.write().unwrap();
                if let Some(job) = guard.as_mut() {
                    job.running = false;
                    job.error = Some(e.to_string());
                    job.finished_at_ms = Some(now_ms());
                }
            }
        }
        let _ = profile_name;
    });

    Json(ApiResponse { ok: true, data: id })
}

async fn scan_status(State(state): State<AppState>) -> Json<ApiResponse<Option<Job>>> {
    let job = state.job.read().unwrap().clone();
    Json(ApiResponse {
        ok: true,
        data: job,
    })
}

async fn list_reports(State(state): State<AppState>) -> Json<ApiResponse<Vec<String>>> {
    let reports = state.reports.read().unwrap();
    let mut ids: Vec<String> = reports.keys().cloned().collect();
    ids.sort();
    ids.reverse();
    Json(ApiResponse {
        ok: true,
        data: ids,
    })
}

async fn get_report(State(state): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    let reports = state.reports.read().unwrap();
    match reports.get(&id) {
        Some(report) => (axum::http::StatusCode::OK, Json(report.clone())).into_response(),
        None => (
            axum::http::StatusCode::NOT_FOUND,
            Json(ApiError {
                ok: false,
                error: "report not found".to_string(),
            }),
        )
            .into_response(),
    }
}

async fn doctor_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let dir = state.modules_dir.read().unwrap().clone();
    match imi_doctor::DoctorResult::by_id(&dir, &id) {
        Ok(result) => {
            let mut lines = Vec::new();
            lines.push(format!(
                "Doctor {}: {}/{} checks passed — {}",
                result.module_id,
                result.checks.iter().filter(|c| c.passed).count(),
                result.checks.len(),
                if result.overall_passed {
                    "HEALTHY"
                } else {
                    "ISSUES"
                }
            ));
            for check in &result.checks {
                lines.push(format!(
                    "  [{}] {} — {}",
                    if check.passed { "✓" } else { "✗" },
                    check.name,
                    check.details
                ));
            }
            (
                axum::http::StatusCode::OK,
                Json(ApiResponse {
                    ok: result.overall_passed,
                    data: lines.join("\n"),
                }),
            )
                .into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(ApiError {
                ok: false,
                error: e.to_string(),
            }),
        )
            .into_response(),
    }
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}
