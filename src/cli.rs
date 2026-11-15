//! CLI Module
//! Command-line interface for imi-core using clap

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::io::Write;

/// IMI Core CLI entry point
#[derive(Parser)]
#[command(name = "imi-core")]
#[command(about = "Modular Cybersecurity Kernel", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Path to plugins directory (default: ~/.imi/plugins)
    #[arg(long, default_value = "~/.imi/plugins")]
    plugins_dir: PathBuf,
}

/// Subcommands for imi-core
#[derive(Subcommand)]
enum Commands {
    /// List all installed plugins
    List {
        /// Filter by category
        #[arg(long)]
        category: Option<String>,
    },

    /// Install a plugin from Git URL or local path
    Install {
        /// Git URL or local path to plugin
        source: String,
    },

    /// Remove an installed plugin
    Remove {
        /// Category/plugin_name format
        plugin: String,
    },

    /// Run a plugin by category/name
    Run {
        /// Category/plugin_name format
        plugin: String,
        /// Target to scan/analyze
        target: String,
        /// Optional flag regex
        #[arg(long)]
        flag_format: Option<String>,
        /// Optional key=val options
        #[arg(long = "opt")]
        options: Vec<String>,
    },

    /// Check plugin health (doctor)
    Doctor {
        /// Category/plugin_name format
        plugin: String,
    },

    /// Auto mode - auto-detect and run appropriate plugin
    Auto {
        /// Target to analyze
        target: String,
        /// Optional flag regex
        #[arg(long)]
        flag_format: Option<String>,
    },
}

/// Run the CLI
pub fn run() -> Result<(), String> {
    let cli = Cli::parse();
    
    // Expand ~ in plugins_dir
    let plugins_dir = if cli.plugins_dir.to_string_lossy().starts_with("~") {
        dirs::home_dir()
            .map(|h| h.join(cli.plugins_dir.to_string_lossy()[2..].trim_start()))
            .unwrap_or(cli.plugins_dir)
    } else {
        cli.plugins_dir.clone()
    };
    
    // Initialize imi-core
    imi_core::init()?;
    
    // Create plugin manager
    let manager = imi_core::manager::PluginManager::default_manager();
    
    match cli.command {
        Commands::List { category } => {
            let plugins = manager.list_by_category(&category.unwrap_or_default());
            print_plugins(&plugins);
        }
        Commands::Install { source } => {
            println!("Installing plugin from: {}\n", source);
            manager.install(&source)?;
            println!("Installation complete!\n");
            println!("Run `imi-core doctor <category>/<plugin>` to verify.\n");
        }
        Commands::Remove { plugin } => {
            manager.remove(&plugin)?;
        }
        Commands::Run { plugin, target, flag_format, options } => {
            // Parse category/plugin_name
            let parts: Vec<&str> = plugin.split('/').collect();
            if parts.len() != 2 {
                return Err("Plugin format should be category/plugin_name".to_string());
            }
            
            let category = parts[0];
            let plugin_name = parts[1];
            
            // Run the plugin
            let plugin_dir = manager.plugins_dir.join(category).join(plugin_name);
            let manifest_path = plugin_dir.join("manifest.toml");
            
            if !manifest_path.exists() {
                return Err(format!("Plugin manifest not found at {:?}", manifest_path));
            }
            
            let content = std::fs::read_to_string(&manifest_path).map_err(|e| format!("Failed to read manifest: {}", e))?;
            let manifest: imi_core::manager::PluginManifest = toml::from_str(&content).map_err(|e| format!("Failed to parse manifest: {}", e))?;
            
            let mut runner = imi_core::runner::PluginRunner::new(plugin_dir, manifest);
            runner.run(&target, flag_format.as_deref(), &options)?;
        }
        Commands::Doctor { plugin } => {
            // Parse category/plugin_name
            let parts: Vec<&str> = plugin.split('/').collect();
            if parts.len() != 2 {
                return Err("Plugin format should be category/plugin_name".to_string());
            }
            
            let category = parts[0];
            let plugin_name = parts[1];
            
            let plugin_dir = manager.plugins_dir.join(category).join(plugin_name);
            
            let result = manager.doctor(&category, &plugin_name);
            match result {
                Ok(doctor_result) => doctor_result.print_report(),
                Err(e) => eprintln!("Error running doctor: {}", e),
            }
        }
        Commands::Auto { target, flag_format } => {
            auto_mode(&manager, &target, flag_format.as_deref())?;
        }
    }
    
    Ok(())
}

fn print_plugins(plugins: &[imi_core::manager::PluginManifest]) {
    println!("=== Installed IMI Plugins ===\n");
    
    if plugins.is_empty() {
        println!("No plugins installed.\n");
        println!("Use `imi-core plugin install <url>` to install plugins.");
        return;
    }
    
    // Simple table
    println!("{:<20} {:<10} v{} | {}", 
        "NAME", "LANG", "VERSION", "DESCRIPTION");
    println!("{:-^60}", "");
    
    for p in plugins {
        println!("{:<20} {:<10} v{} | {}", 
            p.name,
            p.language,
            p.version,
            p.description);
    }
    println!();
}

fn auto_mode(manager: &imi_core::manager::PluginManager, target: &str, flag_format: Option<&str>) -> Result<(), String> {
    println!("=== IMI Auto Mode ===\n");
    println!("Target: {}\n", target);
    
    // Simple auto-detection
    let is_url = target.starts_with("http://") || target.starts_with("https://");
    let is_file = std::path::Path::new(target).exists();
    
    println!("Target analysis:");
    println!("  - URL: {}", is_url);
    println!("  - File: {}", is_file);
    
    if is_url {
        println!("\nAuto-detected: web plugin category");
        println!("Would run: web-recon or similar plugin");
    } else if is_file {
        // Check if ELF binary
        if let Ok(data) = std::fs::read(target) {
            if data.len() >= 4 && data[0..4] == [0x7f, b'E', b'L', b'F'] {
                println!("\nAuto-detected: ELF binary - pwn plugin");
                println!("Would run: pwn-init or similar plugin");
            } else {
                println!("\nAuto-detected: file analysis - triage plugin");
                println!("Would run: omni-analyze or similar plugin");
            }
        }
    } else {
        eprintln!("Could not determine target type");
    }
    
    Ok(())
}

/// Main entry point for the CLI
pub fn main_cli() {
    if let Err(e) = run() {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}