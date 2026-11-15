//! Plugin Doctor Module
//! Performs health checks on installed plugins

use std::path::PathBuf;
use std::process::Command;

/// Doctor check result structure
pub struct DoctorCheck {
    pub name: String,
    pub passed: bool,
    pub details: String,
}

/// Overall doctor result
pub struct DoctorResult {
    pub plugin_name: String,
    pub checks: Vec<DoctorCheck>,
    pub overall_passed: bool,
}

impl DoctorResult {
    /// Run doctor check on a plugin directory
    pub fn check(plugin_dir: &PathBuf) -> Self {
        let mut checks = Vec::new();
        let plugin_name = plugin_dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        // 1. Check directory exists
        checks.push(DoctorCheck {
            name: "directory_exists".to_string(),
            passed: plugin_dir.exists(),
            details: if plugin_dir.exists() {
                "Plugin directory found".to_string()
            } else {
                "Plugin directory not found".to_string()
            }
            .to_string(),
        });

        // 2. Check manifest.toml
        let manifest_path = plugin_dir.join("manifest.toml");
        let manifest_exists = manifest_path.exists();
        checks.push(DoctorCheck {
            name: "manifest_exists".to_string(),
            passed: manifest_exists,
            details: if manifest_exists {
                "manifest.toml found".to_string()
            } else {
                "manifest.toml not found".to_string()
            }
            .to_string(),
        });

        // 3. Parse and validate manifest
        if manifest_exists {
            let content = match std::fs::read_to_string(&manifest_path) {
                Ok(c) => c,
                Err(_) => {
                    return DoctorResult {
                        plugin_name,
                        checks,
                        overall_passed: false,
                    };
                }
            };

            let manifest: toml::Value = match content.parse() {
                Ok(v) => v,
                Err(e) => {
                    checks.push(DoctorCheck {
                        name: "manifest_parse".to_string(),
                        passed: false,
                        details: format!("Failed to parse manifest: {}", e),
                    });
                    return DoctorResult {
                        plugin_name,
                        checks,
                        overall_passed: false,
                    };
                }
            };

            // Check required fields
            let name = manifest.get("name").and_then(|v| v.as_str()).unwrap_or("unknown").to_string();
            let version = manifest.get("version").and_then(|v| v.as_str()).unwrap_or("unknown").to_string();
            let language = manifest.get("language").and_then(|v| v.as_str()).unwrap_or("unknown").to_string();
            let category = manifest.get("category").and_then(|v| v.as_str()).unwrap_or("unknown").to_string();
            let description = manifest.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string();

            checks.push(DoctorCheck {
                name: "manifest_required_fields".to_string(),
                passed: !name.is_empty() && !version.is_empty() && !category.is_empty(),
                details: format!("manifest: name={}, version={}, category={}", name, version, category),
            });

            // Check language is supported
            let supported_languages = vec!["rust", "go", "python"];
            let lang_valid = supported_languages.contains(&language.as_str());
            checks.push(DoctorCheck {
                name: "language_supported".to_string(),
                passed: lang_valid,
                details: format!("language={} (supported: {})", language, supported_languages.join(", ")),
            });

            // Check entrypoint exists
            let entrypoint = manifest.get("entrypoint").and_then(|v| v.as_str());
            let ep_exists = entrypoint.map(|ep| plugin_dir.join(ep).exists()).unwrap_or(false);
            checks.push(DoctorCheck {
                name: "entrypoint_exists".to_string(),
                passed: ep_exists,
                details: format!("entrypoint={} (exists: {})", entrypoint.unwrap_or(""), ep_exists),
            });

            // Check doctor command if specified
            if let Some(doctor_cmd) = manifest.get("doctor_cmd").and_then(|v| v.as_str()) {
                let doctor_path = plugin_dir.join(doctor_cmd);
                let doctor_exists = doctor_path.exists();
                checks.push(DoctorCheck {
                    name: "doctor_command".to_string(),
                    passed: doctor_exists,
                    details: format!("doctor_cmd={} (exists: {})", doctor_cmd, doctor_exists),
                });

                // Actually run the doctor command
                if doctor_exists {
                    let output = Command::new(&doctor_path)
                        .current_dir(plugin_dir)
                        .output();

                    match output {
                        Ok(out) => {
                            checks.push(DoctorCheck {
                                name: "doctor_run".to_string(),
                                passed: out.status.success(),
                                details: format!("doctor exit_code={}", out.status.code().unwrap_or(-1)),
                            });
                        }
                        Err(e) => {
                            checks.push(DoctorCheck {
                                name: "doctor_run".to_string(),
                                passed: false,
                                details: format!("Failed to run doctor: {}", e),
                            });
                        }
                    }
                }
            }
        }

        let overall_passed = checks.iter().all(|c| c.passed);

        DoctorResult {
            plugin_name,
            checks,
            overall_passed,
        }
    }

    /// Print the doctor report in a nice format
    pub fn print_report(&self) {
        println!("=== IMI Plugin Doctor ===\n");
        println!("Plugin: {}\n", self.plugin_name);

        let passed_count = self.checks.iter().filter(|c| c.passed).count();
        let total_count = self.checks.len();

        println!("Results: {}/{} checks passed\n", passed_count, total_count);

        for check in &self.checks {
            let status = if check.passed { "✓" } else { "✗" };
            println!("  [{}] {} - {}", status, check.name, check.details);
        }

        println!();
        if self.overall_passed {
            println!("OVERALL: Plugin is healthy ✓\n");
        } else {
            println!("OVERALL: Plugin has issues ✗\n");
        }

        println!("=== Doctor check complete ===");
    }
}