//! Scan orchestration — ported from grass-core::audit.
//! Loads a profile, discovers modules, runs each in isolation, and produces a report.

use crate::profiles::Profile;
use crate::registry::discover_modules;
use crate::report::{ModuleReport, ScanEvent, ScanReport};
use anyhow::Context;
use imi_module_api::{Limits, Mode, ModuleInput, ModuleStatus, Target, CONTRACT_VERSION};
use serde_json::json;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct ScanOptions<'a> {
    pub profile_path: &'a Path,
    pub modules_dir: &'a Path,
    pub target: Option<&'a str>,
    pub flag_regex: Option<&'a str>,
    pub audit_log_path: Option<&'a Path>,
}

pub fn run_scan(opts: ScanOptions<'_>) -> anyhow::Result<ScanReport> {
    run_scan_with_progress(opts, |_| {})
}

pub fn run_scan_with_progress<F: FnMut(ScanEvent)>(
    opts: ScanOptions<'_>,
    on_event: F,
) -> anyhow::Result<ScanReport> {
    run_scan_with_progress_cancellable(opts, on_event, || false)
}

/// A scan that can be stopped between modules. When `should_cancel` returns
/// true, remaining modules are reported as `skipped`.
pub fn run_scan_with_progress_cancellable<F, C>(
    opts: ScanOptions<'_>,
    mut on_event: F,
    mut should_cancel: C,
) -> anyhow::Result<ScanReport>
where
    F: FnMut(ScanEvent),
    C: FnMut() -> bool,
{
    let started_at_ms = now_ms();
    let scan_id = format!("scan-{started_at_ms}");

    let profile = Profile::load(opts.profile_path)
        .with_context(|| format!("failed to load profile {}", opts.profile_path.display()))?;
    let modules = discover_modules(opts.modules_dir).with_context(|| {
        format!(
            "failed to discover modules in {}",
            opts.modules_dir.display()
        )
    })?;

    let profile_name = if profile.profile.is_empty() {
        opts.profile_path.display().to_string()
    } else {
        profile.profile.clone()
    };

    on_event(ScanEvent::ScanStarted {
        profile: profile_name.clone(),
        total_modules: modules.len(),
    });

    let mut reports = Vec::new();
    let registry = crate::runner::default_registry();
    // Fuzztag-lite: expand target templates (e.g. {{int(1-10)}}) into concrete
    // values. Each module is executed once per expanded target and its
    // findings are merged into one ModuleReport.
    let targets: Vec<Option<String>> = match opts.target.or(profile.target.as_deref()) {
        Some(t) => crate::templating::expand(t)
            .with_context(|| format!("failed to expand target template '{t}'"))?
            .into_iter()
            .map(Some)
            .collect(),
        None => vec![None],
    };
    let flag_regex = opts.flag_regex.or(profile.flag_regex.as_deref());

    for (index, m) in modules.into_iter().enumerate() {
        if should_cancel() {
            let skipped = ModuleReport {
                module_id: m.manifest.id.clone(),
                module_version: m.manifest.version.clone(),
                status: ModuleStatus::Skipped,
                findings: Vec::new(),
                errors: Vec::new(),
                duration_ms: 0,
            };
            on_event(ScanEvent::ModuleFinished {
                module_id: skipped.module_id.clone(),
                status: skipped.status.clone(),
                duration_ms: 0,
                findings: 0,
                errors: 0,
            });
            reports.push(skipped);
            continue;
        }
        on_event(ScanEvent::ModuleStarted {
            module_id: m.manifest.id.clone(),
            index,
            total: index + 1,
        });

        // Profile filtering.
        let module_cfg = profile.modules.get(&m.manifest.id);
        let enabled = module_cfg.map(|c| c.enabled).unwrap_or(true);
        if !enabled {
            let report = ModuleReport {
                module_id: m.manifest.id,
                module_version: m.manifest.version,
                status: ModuleStatus::Skipped,
                findings: Vec::new(),
                errors: Vec::new(),
                duration_ms: 0,
            };
            write_audit_log(opts.audit_log_path, &profile_name, &report);
            on_event(ScanEvent::ModuleFinished {
                module_id: report.module_id.clone(),
                status: report.status.clone(),
                duration_ms: 0,
                findings: 0,
                errors: 0,
            });
            reports.push(report);
            continue;
        }

        let config = module_cfg
            .and_then(|c| {
                if c.config.is_null() {
                    None
                } else {
                    Some(c.config.clone())
                }
            })
            .unwrap_or_else(|| json!({}));

        let extra_args = module_cfg.map(|c| c.args.clone()).unwrap_or_default();

        // Verify declared entrypoint hash before execution (T6).
        if let Err(e) = crate::integrity::verify_module(&m.module_dir, &m.manifest) {
            let report = ModuleReport {
                module_id: m.manifest.id.clone(),
                module_version: m.manifest.version.clone(),
                status: ModuleStatus::Error,
                findings: Vec::new(),
                errors: vec![imi_module_api::ModuleError {
                    code: "INTEGRITY_MISMATCH".to_string(),
                    message: e.to_string(),
                    path: Some(m.manifest.entrypoint.clone()),
                    recoverable: false,
                }],
                duration_ms: 0,
            };
            write_audit_log(opts.audit_log_path, &profile_name, &report);
            reports.push(report);
            continue;
        }

        let run_options = crate::runner::RunOptions {
            timeout_ms: m.manifest.timeout_ms,
            max_output_bytes: 1_048_576,
            extra_args: extra_args.clone(),
            ..Default::default()
        };

        let mut findings = Vec::new();
        let mut errors = Vec::new();
        let mut status = ModuleStatus::Ok;
        let mut duration_ms = 0u128;

        for target_value in &targets {
            let input = ModuleInput {
                contract_version: CONTRACT_VERSION.to_string(),
                module_id: m.manifest.id.clone(),
                mode: Mode::Check,
                target: Target {
                    os: profile
                        .target_os
                        .clone()
                        .unwrap_or_else(|| "linux".to_string()),
                    distro: profile.target_distro.clone(),
                    version: profile.target_version.clone(),
                    role: if profile.target_role.is_empty() {
                        None
                    } else {
                        Some(profile.target_role.clone())
                    },
                    profile: if profile.profile.is_empty() {
                        None
                    } else {
                        Some(profile.profile.clone())
                    },
                    value: target_value.clone(),
                    flag_regex: flag_regex.map(|s| s.to_string()),
                },
                config: config.clone(),
                limits: Limits {
                    timeout_ms: m.manifest.timeout_ms,
                    max_output_bytes: 1_048_576,
                },
            };

            let exec = registry.execute(
                &m.manifest.runner,
                &m.manifest,
                &m.module_dir,
                &input,
                &run_options,
            );

            duration_ms += exec.duration_ms;
            match exec.output {
                Some(out) => {
                    if out.status == ModuleStatus::Error {
                        status = ModuleStatus::Error;
                    } else if out.status == ModuleStatus::Warning && status == ModuleStatus::Ok {
                        status = ModuleStatus::Warning;
                    }
                    findings.extend(out.findings);
                    errors.extend(out.errors);
                }
                None => status = ModuleStatus::Error,
            }
            errors.extend(exec.errors);
        }

        // Surface stream events as informational errors in the report? No —
        // they are already delivered via on_event via the CLI layer if desired.
        // Threat model T4: never let secrets reach reports or audit trails.
        crate::redact::redact_findings(&mut findings);

        for e in &mut errors {
            e.message = crate::redact::redact_text(&e.message);
        }

        let has_non_recoverable = errors.iter().any(|e| !e.recoverable);
        let has_recoverable = errors.iter().any(|e| e.recoverable);
        if has_non_recoverable {
            status = ModuleStatus::Error;
        } else if has_recoverable && matches!(status, ModuleStatus::Ok) {
            status = ModuleStatus::Warning;
        }

        // A `required` module that fails escalates to error regardless.
        if let Some(cfg) = module_cfg {
            if cfg.required && status == ModuleStatus::Error {
                // Already error; keep.
            }
        }

        let report = ModuleReport {
            module_id: m.manifest.id,
            module_version: m.manifest.version,
            status,
            findings,
            errors,
            duration_ms,
        };
        write_audit_log(opts.audit_log_path, &profile_name, &report);
        on_event(ScanEvent::ModuleFinished {
            module_id: report.module_id.clone(),
            status: report.status.clone(),
            duration_ms: report.duration_ms,
            findings: report.findings.len(),
            errors: report.errors.len(),
        });
        reports.push(report);
    }

    let finished_at_ms = now_ms();
    let report = ScanReport::from_modules(
        profile_name,
        profile.target_role,
        targets.first().cloned().flatten(),
        reports,
        scan_id,
        started_at_ms,
        finished_at_ms,
    );
    on_event(ScanEvent::ScanFinished {
        total_modules: report.summary.total_modules,
        findings_total: report.summary.findings_total,
        errors: report.summary.error,
    });
    Ok(report)
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn write_audit_log(path: Option<&Path>, profile: &str, report: &ModuleReport) {
    let Some(path) = path else { return };
    let event = json!({
        "ts_ms": now_ms(),
        "profile": profile,
        "module_id": report.module_id,
        "module_version": report.module_version,
        "status": report.status,
        "duration_ms": report.duration_ms,
        "findings": report.findings.len(),
        "errors": report.errors.len(),
    });
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{}", event);
    }
}
