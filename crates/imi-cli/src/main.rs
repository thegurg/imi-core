//! # imi-core CLI
//! Command-line interface for the unified modular security kernel.

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use imi_kernel::{
    default_modules_dir, default_profiles_dir, discover_modules, run_scan, ScanOptions, ScanReport,
};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(name = "imi-core", version, about = "Modular cybersecurity kernel")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Modules directory (default: ~/.imi/modules)
    #[arg(long, global = true)]
    modules_dir: Option<PathBuf>,

    /// Profiles directory (default: ~/.imi/profiles)
    #[arg(long, global = true)]
    profiles_dir: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Initialize imi-core directories
    Init,

    /// Module operations
    Modules {
        #[command(subcommand)]
        command: ModuleCommands,
    },

    /// Run a security scan using a profile
    Scan {
        /// Path to profile TOML file (or profile name in profiles dir)
        #[arg(long)]
        profile: String,
        /// Concrete target (URL, file, host) for this scan
        #[arg(long)]
        target: Option<String>,
        /// Flag regex for CTF-style modules
        #[arg(long)]
        flag_regex: Option<String>,
        /// Output format
        #[arg(long, default_value = "text")]
        format: OutputFormat,
        /// Write report to file
        #[arg(long)]
        output: Option<PathBuf>,
        /// Append a JSONL audit log
        #[arg(long)]
        audit_log: Option<PathBuf>,
        /// Exit 1 when any finding is present
        #[arg(long, default_value_t = false)]
        fail_on_findings: bool,
    },

    /// Run a single module directly (no profile)
    Run {
        /// Module id
        module: String,
        /// Target value
        #[arg(long)]
        target: String,
        /// Flag regex
        #[arg(long)]
        flag_regex: Option<String>,
        /// Container image override for the module's runner
        #[arg(long)]
        image: Option<String>,
        /// Container memory limit in MiB
        #[arg(long)]
        memory: Option<u64>,
        /// Container CPU quota
        #[arg(long)]
        cpus: Option<f32>,
        /// Runner adapter override (native, container, nix, bubblewrap)
        #[arg(long)]
        runner: Option<String>,
        /// Generate and apply a seccomp profile for container runs
        #[arg(long, default_value_t = false)]
        apply_seccomp: bool,
    },

    /// Check module health
    Doctor {
        /// Module id
        module: String,
    },

    /// Render a saved JSON report as text or JSON
    Report {
        /// Path to a JSON report file
        input: PathBuf,
        /// Output format
        #[arg(long, default_value = "text")]
        format: OutputFormat,
        /// Annotate findings with CIS control references
        #[arg(long, default_value_t = false)]
        compliance: bool,
    },

    /// Workflow orchestration
    Workflow {
        #[command(subcommand)]
        command: WorkflowCommands,
    },

    /// Generate sandbox profiles for a module
    Sandbox {
        #[command(subcommand)]
        command: SandboxCommands,
    },

    /// Plugin management
    Plugin {
        #[command(subcommand)]
        command: PluginCommands,
    },
}

#[derive(Subcommand, Debug)]
enum ModuleCommands {
    /// List discovered modules
    List {
        /// Filter by module type (audit, triage, forensic, ...)
        #[arg(long)]
        kind: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
enum WorkflowCommands {
    /// List defined workflows
    List {
        /// Workflows directory
        #[arg(long, default_value = "workflows")]
        dir: PathBuf,
    },
    /// Run a workflow by name (or path to a .toml file)
    Run {
        /// Workflow name or path
        workflow: String,
        /// Target override
        #[arg(long)]
        target: Option<String>,
        /// Flag regex override
        #[arg(long)]
        flag_regex: Option<String>,
        /// Workflows directory
        #[arg(long, default_value = "workflows")]
        dir: PathBuf,
        /// Output format
        #[arg(long, default_value = "text")]
        format: OutputFormat,
    },
}

#[derive(Subcommand, Debug)]
enum SandboxCommands {
    /// Print an AppArmor profile for a module
    Profile {
        /// Module id
        module: String,
    },
    /// Print a Docker seccomp JSON profile for a module
    Seccomp {
        /// Module id
        module: String,
    },
    /// Write a generated AppArmor profile (optionally install system-wide)
    Enforce {
        /// Module id
        module: String,
        /// Write to /etc/apparmor.d and load with apparmor_parser (needs root)
        #[arg(long, default_value_t = false)]
        install: bool,
    },
}

#[derive(Subcommand, Debug)]
enum PluginCommands {
    /// Install a module from a Git URL or local path
    Install {
        /// Source URL, local path, or registry module id
        source: String,
        /// Registry modules directory (default: --modules-dir)
        #[arg(long)]
        registry_dir: Option<PathBuf>,
    },
    /// Remove an installed module by id
    Remove {
        /// Module id
        module: String,
    },
    /// Create a new module skeleton
    New {
        /// Category directory (audit, triage, web, ...)
        category: String,
        /// Module id
        id: String,
        /// Implementation language
        #[arg(long, default_value = "python")]
        lang: String,
    },
}

#[derive(Clone, Debug, ValueEnum)]
enum OutputFormat {
    Text,
    Json,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}

fn modules_dir(cli: &Cli) -> PathBuf {
    cli.modules_dir.clone().unwrap_or_else(default_modules_dir)
}

fn profiles_dir(cli: &Cli) -> PathBuf {
    cli.profiles_dir
        .clone()
        .unwrap_or_else(default_profiles_dir)
}

fn resolve_profile(dir: &Path, name: &str) -> PathBuf {
    let p = PathBuf::from(name);
    if p.exists() {
        p
    } else {
        let with_ext = dir.join(format!("{}.toml", name));
        if with_ext.exists() {
            with_ext
        } else {
            dir.join(name)
        }
    }
}

fn load_cis_mapping() -> Result<std::collections::HashMap<String, Vec<String>>> {
    let path = PathBuf::from("compliance/cis-baseline.toml");
    let content = std::fs::read_to_string(&path)
        .map_err(|e| anyhow::anyhow!("failed to read {}: {}", path.display(), e))?;
    let parsed: toml::Value = toml::from_str(&content)?;
    let mut result = std::collections::HashMap::new();
    if let Some(controls) = parsed.get("controls").and_then(|v| v.as_table()) {
        for (id, value) in controls {
            let refs = value
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            result.insert(id.clone(), refs);
        }
    }
    Ok(result)
}

fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    let modules = modules_dir(&cli);
    let profiles = profiles_dir(&cli);

    match &cli.command {
        Commands::Init => {
            imi_kernel::init().map_err(|e| anyhow::anyhow!(e))?;
            println!("imi-core initialized");
            println!("modules: {}", modules.display());
            println!("profiles: {}", profiles.display());
            Ok(ExitCode::SUCCESS)
        }

        Commands::Modules { command } => match command {
            ModuleCommands::List { kind } => {
                let found = discover_modules(&modules)?;
                if found.is_empty() {
                    println!("No modules found in {}", modules.display());
                    return Ok(ExitCode::SUCCESS);
                }
                println!(
                    "{:<24} {:<10} {:<12} {:<10}",
                    "ID", "VERSION", "TYPE", "LANG"
                );
                println!("{}", "-".repeat(60));
                for m in found {
                    let type_str = format!("{:?}", m.manifest.module_type).to_lowercase();
                    if let Some(k) = kind {
                        if type_str != *k {
                            continue;
                        }
                    }
                    println!(
                        "{:<24} {:<10} {:<12} {:<10} {}",
                        m.manifest.id,
                        m.manifest.version,
                        type_str,
                        m.manifest.language,
                        m.manifest.description
                    );
                }
                Ok(ExitCode::SUCCESS)
            }
        },

        Commands::Scan {
            profile,
            target,
            flag_regex,
            format,
            output,
            audit_log,
            fail_on_findings,
        } => {
            let profile_path = resolve_profile(&profiles, profile);
            let report = run_scan(ScanOptions {
                profile_path: &profile_path,
                modules_dir: &modules,
                target: target.as_deref(),
                flag_regex: flag_regex.as_deref(),
                audit_log_path: audit_log.as_deref(),
            })?;

            let rendered = match format {
                OutputFormat::Text => report.to_text(),
                OutputFormat::Json => serde_json::to_string_pretty(&report)?,
            };

            if let Some(path) = output {
                std::fs::write(path, &rendered)?;
                println!("Report written to {}", path.display());
            } else {
                println!("{rendered}");
            }

            if report.has_execution_errors() {
                return Ok(ExitCode::from(2));
            }
            if report.has_high_or_critical()
                || (*fail_on_findings && report.summary.findings_total > 0)
            {
                return Ok(ExitCode::from(1));
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Run {
            module,
            target,
            flag_regex,
            image,
            memory,
            cpus,
            runner,
            apply_seccomp,
        } => {
            // Build a temporary inline profile selecting just this module.
            let found = discover_modules(&modules)?;
            let m = found
                .iter()
                .find(|m| m.manifest.id == *module)
                .ok_or_else(|| anyhow::anyhow!("module not found: {}", module))?;

            let input = imi_module_api::build_input(
                &m.manifest.id,
                imi_module_api::Target {
                    os: "linux".into(),
                    distro: None,
                    version: None,
                    role: None,
                    profile: None,
                    value: Some(target.clone()),
                    flag_regex: flag_regex.clone(),
                },
                serde_json::json!({}),
            );
            let mut options = imi_kernel::runner::RunOptions {
                timeout_ms: m.manifest.timeout_ms,
                max_output_bytes: 1_048_576,
                extra_args: m.manifest.args.clone(),
                ..Default::default()
            };
            if let Some(img) = image {
                options.image = img.clone();
            }
            options.memory_mb = *memory;
            options.cpus = *cpus;
            options.apply_seccomp = *apply_seccomp;
            let registry = imi_kernel::runner::default_registry();
            let runner_name = runner.clone().unwrap_or_else(|| m.manifest.runner.clone());
            let exec = registry.execute(&runner_name, &m.manifest, &m.module_dir, &input, &options);

            for event in &exec.stream_events {
                match event {
                    imi_module_api::StreamEvent::Log { level, msg } => {
                        println!("[{}] {}", level, msg)
                    }
                    imi_module_api::StreamEvent::Progress { percent, msg } => {
                        println!("[{}%] {}", percent, msg)
                    }
                    imi_module_api::StreamEvent::Finding { finding } => {
                        println!("[finding] {} — {}", finding.id, finding.title)
                    }
                }
            }
            if let Some(out) = exec.output {
                println!("{}", serde_json::to_string_pretty(&out)?);
            }
            for e in &exec.errors {
                eprintln!("[{}] {}", e.code, e.message);
            }
            if exec.status == imi_module_api::ModuleStatus::Error {
                Ok(ExitCode::from(2))
            } else {
                Ok(ExitCode::SUCCESS)
            }
        }

        Commands::Report {
            input,
            format,
            compliance,
        } => {
            let content = std::fs::read_to_string(input)?;
            let report: ScanReport = serde_json::from_str(&content)?;
            match format {
                OutputFormat::Text => println!("{}", report.to_text()),
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&report)?),
            }
            if *compliance {
                let mapping = load_cis_mapping()?;
                println!("\n=== CIS control mapping ===");
                for module in &report.modules {
                    for finding in &module.findings {
                        if let Some(controls) = mapping.get(&finding.id) {
                            println!("  {} → {}", finding.id, controls.join("; "));
                        }
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Doctor { module } => {
            let result = imi_doctor::DoctorResult::by_id(&modules, module)?;
            result.print_report();
            if result.overall_passed {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::from(1))
            }
        }

        Commands::Workflow { command } => match command {
            WorkflowCommands::List { dir } => {
                let workflows = imi_workflow::list_workflows(dir)?;
                if workflows.is_empty() {
                    println!("No workflows found in {}", dir.display());
                } else {
                    println!("{:<24} {:<8} DESCRIPTION", "NAME", "STEPS");
                    println!("{}", "-".repeat(60));
                    for (_, w) in workflows {
                        println!("{:<24} {:<8} {}", w.name, w.steps.len(), w.description);
                    }
                }
                Ok(ExitCode::SUCCESS)
            }
            WorkflowCommands::Run {
                workflow,
                target,
                flag_regex,
                dir,
                format,
            } => {
                let path = {
                    let p = PathBuf::from(&workflow);
                    if p.exists() {
                        p
                    } else {
                        dir.join(format!("{workflow}.toml"))
                    }
                };
                let wf = imi_workflow::Workflow::load(&path)?;
                let report = imi_workflow::run_workflow(
                    &wf,
                    &modules,
                    target.as_deref(),
                    flag_regex.as_deref(),
                )?;
                match format {
                    OutputFormat::Text => println!("{}", report.to_text()),
                    OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&report)?),
                }
                if report.total_errors > 0 {
                    Ok(ExitCode::from(2))
                } else {
                    Ok(ExitCode::SUCCESS)
                }
            }
        },

        Commands::Sandbox { command } => {
            let found = discover_modules(&modules)?;
            let module = found
                .iter()
                .find(|m| {
                    m.manifest.id
                        == match &command {
                            SandboxCommands::Profile { module }
                            | SandboxCommands::Seccomp { module }
                            | SandboxCommands::Enforce { module, .. } => module.as_str(),
                        }
                })
                .ok_or_else(|| anyhow::anyhow!("module not found"))?;
            match command {
                SandboxCommands::Profile { .. } => {
                    println!(
                        "{}",
                        imi_kernel::sandbox::apparmor_profile(&module.manifest)
                    );
                }
                SandboxCommands::Seccomp { .. } => {
                    println!("{}", imi_kernel::sandbox::seccomp_profile(&module.manifest));
                }
                SandboxCommands::Enforce { install, .. } => {
                    let profile = imi_kernel::sandbox::apparmor_profile(&module.manifest);
                    let filename = format!("imi-{}", module.manifest.id);
                    let target = if *install {
                        PathBuf::from("/etc/apparmor.d").join(&filename)
                    } else {
                        let dir = dirs::home_dir()
                            .unwrap_or_default()
                            .join(".imi")
                            .join("apparmor");
                        let _ = std::fs::create_dir_all(&dir);
                        dir.join(&filename)
                    };
                    std::fs::write(&target, &profile).map_err(|e| {
                        anyhow::anyhow!(
                            "failed to write {}{}: {}",
                            target.display(),
                            if *install { " (root required?)" } else { "" },
                            e
                        )
                    })?;
                    println!("Wrote AppArmor profile to {}", target.display());
                    if *install {
                        let result = std::process::Command::new("apparmor_parser")
                            .arg("-r")
                            .arg(&target)
                            .output();
                        match result {
                            Ok(out) if out.status.success() => {
                                println!("Profile loaded successfully")
                            }
                            Ok(out) => anyhow::bail!(
                                "apparmor_parser failed: {}",
                                String::from_utf8_lossy(&out.stderr)
                            ),
                            Err(e) => anyhow::bail!("apparmor_parser unavailable: {e}"),
                        }
                    } else {
                        println!("Review it, then: sudo cp {} /etc/apparmor.d/ && sudo apparmor_parser -r /etc/apparmor.d/{}", target.display(), filename);
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }

        Commands::Plugin { command } => match command {
            PluginCommands::Install {
                source,
                registry_dir,
            } => {
                let dir = if imi_kernel::registry_index::is_registry_id(source) {
                    let registry = registry_dir.clone().unwrap_or_else(|| modules.clone());
                    imi_installer::install_from_registry(&registry, &modules, source)?
                } else {
                    imi_installer::install(&modules, source)?
                };
                println!("Installed module at {}", dir.display());
                Ok(ExitCode::SUCCESS)
            }
            PluginCommands::Remove { module } => {
                imi_installer::remove(&modules, module)?;
                Ok(ExitCode::SUCCESS)
            }
            PluginCommands::New { category, id, lang } => {
                let dir = imi_installer::new_module(&modules, category, id, lang)?;
                println!("New module: {}", dir.display());
                Ok(ExitCode::SUCCESS)
            }
        },
    }
}
