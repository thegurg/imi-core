//! # imi-web — Web UI and REST API for imi-core
//! Ported and simplified from grass-web.

use anyhow::Result;
use axum::{routing::get, Json, Router};
use clap::Parser;
use imi_kernel::discover_modules;
use serde::Serialize;
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "imi-web", about = "Web UI for imi-core")]
struct Args {
    #[arg(long, default_value = "127.0.0.1:8080")]
    bind: SocketAddr,
    #[arg(long, default_value = "modules")]
    modules_dir: PathBuf,
}

#[derive(Serialize)]
struct ModuleInfo {
    id: String,
    version: String,
    name: String,
    description: String,
    module_type: String,
    language: String,
    entrypoint: String,
}

#[derive(Serialize)]
struct ApiResponse<T> {
    ok: bool,
    data: T,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let modules_dir = args.modules_dir.clone();

    let app = Router::new()
        .route("/", get(root))
        .route("/api/health", get(health))
        .route(
            "/api/modules",
            get(move || modules_handler(modules_dir.clone())),
        );

    println!("imi-web listening on http://{}", args.bind);
    let listener = tokio::net::TcpListener::bind(args.bind).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn root() -> &'static str {
    "imi-core web UI — see /api/modules and /api/health"
}

async fn health() -> Json<ApiResponse<&'static str>> {
    Json(ApiResponse {
        ok: true,
        data: "healthy",
    })
}

async fn modules_handler(dir: PathBuf) -> Json<ApiResponse<Vec<ModuleInfo>>> {
    let modules = discover_modules(&dir).unwrap_or_default();
    let data = modules
        .into_iter()
        .map(|m| ModuleInfo {
            id: m.manifest.id,
            version: m.manifest.version,
            name: m.manifest.name,
            description: m.manifest.description,
            module_type: format!("{:?}", m.manifest.module_type).to_lowercase(),
            language: m.manifest.language,
            entrypoint: m.manifest.entrypoint,
        })
        .collect();
    Json(ApiResponse { ok: true, data })
}
