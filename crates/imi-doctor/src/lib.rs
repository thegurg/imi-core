//! # imi-doctor — Module health checks
//!
//! Validates that a module is correctly installed and ready to run:
//! manifest integrity, entrypoint presence/executability, hook scripts,
//! language-specific files, and optionally runs the module's `doctor_cmd`.

use imi_kernel::registry::find_module;
use imi_module_api::Manifest;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One doctor check result.
#[derive(Debug, Clone)]
pub struct DoctorCheck {
    pub name: String,
    pub passed: bool,
    pub details: String,
}

/// Overall doctor result.
#[derive(Debug, Clone)]
pub struct DoctorResult {
    pub module_id: String,
    pub checks: Vec<DoctorCheck>,
    pub overall_passed: bool,
}

impl DoctorResult {
    /// Run a full doctor check on a module directory.
    pub fn check(module_dir: &Path) -> Self {
        let mut checks = Vec::new();
        let module_id = module_dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        checks.push(DoctorCheck {
            name: "directory_exists".into(),
            passed: module_dir.exists(),
            details: if module_dir.exists() {
                "module directory found".into()
            } else {
                "module directory not found".into()
            },
        });

        // Locate manifest.
        let json_path = module_dir.join("manifest.json");
        let toml_path = module_dir.join("manifest.toml");
        let manifest_path = if json_path.exists() {
            Some(json_path)
        } else if toml_path.exists() {
            Some(toml_path)
        } else {
            None
        };

        checks.push(DoctorCheck {
            name: "manifest_exists".into(),
            passed: manifest_path.is_some(),
            details: match &manifest_path {
                Some(p) => format!("found {}", p.file_name().unwrap().to_string_lossy()),
                None => "neither manifest.json nor manifest.toml found".into(),
            },
        });

        let manifest: Option<Manifest> = manifest_path.as_ref().and_then(|p| {
            let content = std::fs::read_to_string(p).ok()?;
            if p.extension().map(|e| e == "json").unwrap_or(false) {
                serde_json::from_str(&content).ok()
            } else {
                toml::from_str(&content).ok()
            }
        });

        if let Some(ref m) = manifest {
            checks.push(DoctorCheck {
                name: "manifest_parse".into(),
                passed: true,
                details: format!("id={} version={} type={:?}", m.id, m.version, m.module_type),
            });

            let validation = imi_kernel::validate::validate_manifest(m);
            checks.push(DoctorCheck {
                name: "manifest_valid".into(),
                passed: validation.is_empty(),
                details: if validation.is_empty() {
                    "all required fields present and valid".into()
                } else {
                    validation
                        .iter()
                        .map(|e| format!("{}: {}", e.code, e.message))
                        .collect::<Vec<_>>()
                        .join("; ")
                },
            });

            // Entrypoint.
            let ep = module_dir.join(&m.entrypoint);
            checks.push(DoctorCheck {
                name: "entrypoint_exists".into(),
                passed: ep.exists(),
                details: format!("{} (exists: {})", m.entrypoint, ep.exists()),
            });
            if ep.exists() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mode = std::fs::metadata(&ep)
                        .map(|m| m.permissions().mode())
                        .unwrap_or(0);
                    checks.push(DoctorCheck {
                        name: "entrypoint_executable".into(),
                        passed: mode & 0o111 != 0,
                        details: format!("permissions: {:o}", mode & 0o777),
                    });
                }
            }

            // Integrity (optional hash declared in manifest).
            if m.entrypoint_sha256.is_some() {
                match imi_kernel::integrity::verify_module(module_dir, m) {
                    Ok(()) => checks.push(DoctorCheck {
                        name: "entrypoint_hash".into(),
                        passed: true,
                        details: "SHA-256 matches manifest".into(),
                    }),
                    Err(e) => checks.push(DoctorCheck {
                        name: "entrypoint_hash".into(),
                        passed: false,
                        details: e.to_string(),
                    }),
                }
            }

            // Hooks.
            for (name, cmd) in [
                ("doctor_cmd", &m.doctor_cmd),
                ("installer_cmd", &m.installer_cmd),
            ] {
                if let Some(cmd) = cmd {
                    let path = module_dir.join(cmd);
                    checks.push(DoctorCheck {
                        name: format!("{}_exists", name),
                        passed: path.exists(),
                        details: format!("{} (exists: {})", cmd, path.exists()),
                    });
                }
            }

            // Language-specific files (look in module root or bin/).
            let language_file = match m.language.as_str() {
                "rust" => Some(("Cargo.toml", vec!["Cargo.toml"])),
                "go" => Some(("go.mod", vec!["go.mod"])),
                "python" => {
                    // Accept any Python-ish source: run.py, bin/*, *.py anywhere.
                    let found = std::fs::read_dir(module_dir)
                        .ok()
                        .map(|entries| {
                            entries.flatten().any(|e| {
                                let n = e.file_name().to_string_lossy().to_string();
                                n.ends_with(".py") || e.path().join("bin").exists()
                            })
                        })
                        .unwrap_or(false)
                        || module_dir.join("bin").exists();
                    checks.push(DoctorCheck {
                        name: "language_python_file".into(),
                        passed: found,
                        details: if found {
                            "Python source directory present".into()
                        } else {
                            "no Python source found".into()
                        },
                    });
                    None
                }
                _ => None,
            };
            if let Some((label, candidates)) = language_file {
                let found = candidates.iter().find(|c| module_dir.join(c).exists());
                checks.push(DoctorCheck {
                    name: format!("language_{}_file", m.language),
                    passed: found.is_some(),
                    details: match found {
                        Some(f) => format!("{} found at {}", label, f),
                        None => format!("{} not found (checked: {})", label, candidates.join(", ")),
                    },
                });
            }
        } else if manifest_path.is_some() {
            checks.push(DoctorCheck {
                name: "manifest_parse".into(),
                passed: false,
                details: "manifest exists but could not be parsed".into(),
            });
        }

        // Run the module's own doctor command if present.
        if let Some(ref m) = manifest {
            if let Some(cmd) = &m.doctor_cmd {
                let script = module_dir.join(cmd);
                if script.exists() {
                    let absolute = if script.is_absolute() {
                        script.clone()
                    } else {
                        std::env::current_dir().unwrap_or_default().join(&script)
                    };
                    let result = Command::new(&absolute).current_dir(module_dir).output();
                    match result {
                        Ok(out) => checks.push(DoctorCheck {
                            name: "doctor_cmd_run".into(),
                            passed: out.status.success(),
                            details: format!(
                                "exit_code={} stdout={:?}",
                                out.status.code().unwrap_or(-1),
                                String::from_utf8_lossy(&out.stdout).trim()
                            ),
                        }),
                        Err(e) => checks.push(DoctorCheck {
                            name: "doctor_cmd_run".into(),
                            passed: false,
                            details: format!("failed to execute: {e}"),
                        }),
                    }
                }
            }
        }

        let overall_passed = checks.iter().all(|c| c.passed);
        DoctorResult {
            module_id,
            checks,
            overall_passed,
        }
    }

    /// Look up a module by id under a modules directory and run its doctor.
    pub fn by_id(modules_dir: &Path, id: &str) -> anyhow::Result<Self> {
        let module = find_module(modules_dir, id)?;
        Ok(match module {
            Some(m) => Self::check(&m.module_dir),
            None => Self {
                module_id: id.to_string(),
                checks: vec![DoctorCheck {
                    name: "module_found".into(),
                    passed: false,
                    details: format!("no module with id '{}' under {:?}", id, modules_dir),
                }],
                overall_passed: false,
            },
        })
    }

    /// Print a human-readable report.
    pub fn print_report(&self) {
        println!("=== imi-core Module Doctor ===\n");
        println!("Module: {}\n", self.module_id);
        let passed = self.checks.iter().filter(|c| c.passed).count();
        println!("Results: {}/{} checks passed\n", passed, self.checks.len());
        for check in &self.checks {
            let mark = if check.passed { "✓" } else { "✗" };
            println!("  [{}] {} — {}", mark, check.name, check.details);
        }
        println!();
        if self.overall_passed {
            println!("OVERALL: module is healthy ✓\n");
        } else {
            println!("OVERALL: module has issues ✗\n");
        }
    }
}

/// Convenience: doctor a directory by path.
pub fn doctor_module(module_dir: &PathBuf) -> DoctorResult {
    DoctorResult::check(module_dir)
}
