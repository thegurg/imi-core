use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// IMI Core - Modular Cybersecurity Kernel
#[derive(Parser)]
#[command(name = "imi-core")]
#[command(about = "Modular cybersecurity kernel with plugin system", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Path to plugins directory (default: ~/.imi/plugins)
    #[arg(long, default_value = "~/.imi/plugins")]
    plugins_dir: PathBuf,
}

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

fn main() {
    let cli = Cli::parse();

    // Expand ~ in plugins_dir
    let plugins_dir = if cli.plugins_dir.to_string_lossy().starts_with("~") {
        dirs::home_dir()
            .map(|h| h.join(cli.plugins_dir.to_string_lossy()[2..].trim_start()))
            .unwrap_or(cli.plugins_dir)
    } else {
        cli.plugins_dir.clone()
    };

    std::fs::create_dir_all(&plugins_dir).expect("Failed to create plugins directory");

    match cli.command {
        Commands::List { category } => {
            list_plugins(&plugins_dir, &category);
        }
        Commands::Install { source } => {
            install_plugin(&plugins_dir, &source);
        }
        Commands::Remove { plugin } => {
            remove_plugin(&plugins_dir, &plugin);
        }
        Commands::Run { plugin, target, flag_format, options } => {
            run_plugin(&plugins_dir, &plugin, &target, flag_format.as_deref(), &options);
        }
        Commands::Doctor { plugin } => {
            doctor_plugin(&plugins_dir, &plugin);
        }
        Commands::Auto { target, flag_format } => {
            auto_mode(&plugins_dir, &target, flag_format.as_deref());
        }
    }
}

fn list_plugins(plugins_dir: &std::path::Path, category: &Option<String>) {
    println!("=== Installed IMI Plugins ===\n");
    
    let mut plugins = Vec::new();
    
    if let Ok(entries) = std::fs::read_dir(plugins_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let manifest_path = path.join("manifest.toml");
            
            if manifest_path.exists() {
                if let Ok(content) = std::fs::read_to_string(&manifest_path) {
                    let plugin = parse_manifest(&content);
                    if category.as_ref().map_or(true, |c| plugin.category.as_deref() == Some(c.as_str())) {
                        plugins.push(plugin);
                    }
                }
            }
        }
    }

    if plugins.is_empty() {
        println!("No plugins installed.\nUse `imi-core plugin install <url>` to install plugins.");
        return;
    }

    // Simple table output
    println!("{:<20} {:<10} v{} | {}", 
        "NAME", "LANG", "VERSION", "DESCRIPTION"
    );
    println!("{:-^60}", "");
    
    for p in &plugins {
        println!("{:<20} {:<10} v{} | {}", 
            p.name.as_deref().unwrap_or("unknown"),
            p.language.as_deref().unwrap_or("unknown"),
            p.version.as_deref().unwrap_or("unknown"),
            p.description.as_deref().unwrap_or("").to_string()
        );
    }
    println!();
}

fn parse_manifest(content: &str) -> PluginInfo {
    let data: toml::Value = match content.parse() {
        Ok(v) => v,
        Err(_) => return PluginInfo::default(),
    };
    PluginInfo {
        name: data.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()),
        version: data.get("version").and_then(|v| v.as_str()).map(|s| s.to_string()),
        category: data.get("category").and_then(|v| v.as_str()).map(|s| s.to_string()),
        description: data.get("description").and_then(|v| v.as_str()).map(|s| s.to_string()),
        language: data.get("language").and_then(|v| v.as_str()).map(|s| s.to_string()),
    }
}

#[derive(Default)]
struct PluginInfo {
    name: Option<String>,
    version: Option<String>,
    category: Option<String>,
    description: Option<String>,
    language: Option<String>,
}

struct PluginInfoRaw {
    name: Option<String>,
    version: Option<String>,
    category: Option<String>,
    description: Option<String>,
    language: Option<String>,
}

impl PluginInfoRaw {
    fn as_deref(&self, field: &str) -> &str {
        match field {
            "name" => self.name.as_deref().unwrap_or("unknown"),
            "version" => self.version.as_deref().unwrap_or("unknown"),
            "category" => self.category.as_deref().unwrap_or("unknown"),
            "description" => self.description.as_deref().unwrap_or(""),
            _ => "unknown",
        }
    }
}

fn install_plugin(plugins_dir: &std::path::Path, source: &str) {
    println!("Installing plugin from: {}\n", source);
    
    if source.starts_with("http://")
        || source.starts_with("https://")
        || source.starts_with("git@")
        || source.starts_with("git://")
    {
        println!("Git installation not fully implemented in this demo.");
        println!("Would: git clone {} <temp_dir>", source);
    } else {
        let source_path = std::path::Path::new(source);
        if !source_path.exists() {
            eprintln!("Error: Path does not exist: {}", source);
            return;
        }
        
        let file_name = source_path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let target_dir = plugins_dir.join(&file_name);
        
        let _ = std::fs::remove_dir_all(&target_dir);
        
        if source_path.is_dir() {
            copy_dir_all(source_path, &target_dir).expect("Failed to copy plugin directory");
            println!("Plugin copied to: {:?}", target_dir);
        } else {
            eprintln!("Error: Source is not a directory");
        }
    }
}

fn copy_dir_all(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            let new_dir = dst.join(entry.file_name());
            copy_dir_all(&entry.path(), &new_dir)?;
        } else {
            let new_file = dst.join(entry.file_name());
            std::fs::copy(&entry.path(), &new_file)?;
        }
    }
    Ok(())
}

fn remove_plugin(plugins_dir: &std::path::Path, plugin: &str) {
    let parts: Vec<&str> = plugin.split('/').collect();
    let plugin_name = if parts.len() == 2 {
        parts[1].to_string()
    } else {
        parts[0].to_string()
    };
    
    let target_dir = plugins_dir.join(&plugin_name);
    
    if target_dir.exists() {
        let _ = std::fs::remove_dir_all(&target_dir);
        println!("Plugin removed: {}", plugin_name);
    } else {
        eprintln!("Error: Plugin not found: {}", plugin_name);
    }
}

fn run_plugin(plugins_dir: &std::path::Path, plugin: &str, target: &str, flag_format: Option<&str>, options: &[String]) {
    let parts: Vec<&str> = plugin.split('/').collect();
    if parts.len() != 2 {
        eprintln!("Error: Plugin format should be category/plugin_name");
        return;
    }
    let category = parts[0];
    let name = parts[1];
    
    let plugin_dir = plugins_dir.join(category).join(name);
    let manifest_path = plugin_dir.join("manifest.toml");
    
    if !manifest_path.exists() {
        eprintln!("Error: Plugin manifest not found at {:?}", manifest_path);
        return;
    }
    
    let manifest_content = std::fs::read_to_string(&manifest_path).expect("Failed to read manifest");
    let manifest: toml::Value = manifest_content.parse().expect("Failed to parse manifest");
    
    let language = manifest.get("language").and_then(|v| v.as_str()).unwrap_or("rust");
    let entrypoint = manifest.get("entrypoint").and_then(|v| v.as_str()).unwrap_or("./plugin");
    let args_from_manifest: Vec<String> = manifest.get("args").and_then(|v| v.as_array()).map(|arr| {
        arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect::<Vec<_>>()
    }).unwrap_or_default();
    
    println!("=== Running plugin: {}/{} ===\n", category, name);
    println!("Language: {}", language);
    println!("Target: {}", target);
    println!("Entrypoint: {}", entrypoint);
    
    // Build argument vector
    let mut plugin_args: Vec<String> = vec![target.to_string()];
    
    for arg in &args_from_manifest {
        plugin_args.push(arg.clone());
    }
    
    for opt in options {
        plugin_args.push(opt.clone());
    }
    
    if let Some(ff) = flag_format {
        plugin_args.push(ff.to_string());
    }
    
    println!("Args: {:?}\n", plugin_args);
    
    // Execute plugin
    execute_plugin(&plugin_dir, language, entrypoint, &plugin_args);
}

fn execute_plugin(plugin_dir: &std::path::Path, language: &str, entrypoint: &str, args: &[String]) {
    match language {
        "rust" => execute_rust_plugin(plugin_dir, entrypoint, args),
        "go" => execute_go_plugin(plugin_dir, entrypoint, args),
        "python" => execute_python_plugin(plugin_dir, entrypoint, args),
        _ => eprintln!("Unsupported language: {}", language),
    }
}

fn execute_rust_plugin(plugin_dir: &std::path::Path, entrypoint: &str, args: &[String]) {
    let binary_path = plugin_dir.join(entrypoint);
    
    if binary_path.exists() {
        run_plugin_binary(&binary_path, args);
    } else {
        // Try as binary name in PATH
        eprintln!("Rust plugin binary not found: {}", entrypoint);
        // Try to compile
        compile_and_run_rust_plugin(plugin_dir, entrypoint, args);
    }
}

fn execute_go_plugin(plugin_dir: &std::path::Path, entrypoint: &str, args: &[String]) {
    let binary_path = plugin_dir.join(entrypoint);
    
    if binary_path.exists() {
        run_plugin_binary(&binary_path, args);
    } else {
        eprintln!("Go plugin binary not found: {}", entrypoint);
        eprintln!("To build: go build -o <binary> main.go");
    }
}

fn execute_python_plugin(plugin_dir: &std::path::Path, entrypoint: &str, args: &[String]) {
    let script_path = plugin_dir.join(entrypoint);
    
    if script_path.exists() {
        run_python_script(&script_path, args);
    } else {
        eprintln!("Python script not found: {}", entrypoint);
    }
}

fn run_plugin_binary(binary_path: &std::path::Path, args: &[String]) {
    use std::process::Command;
    use std::io::BufRead;
    
    let mut cmd = Command::new(binary_path);
    cmd.stdin(std::process::Stdio::piped())
       .stdout(std::process::Stdio::piped())
       .stderr(std::process::Stdio::piped());
    
    for arg in args {
        cmd.arg(arg);
    }
    
    match cmd.spawn() {
        Ok(mut child) => {
            // Read output
            if let Some(stdout) = child.stdout.take() {
                let reader = std::io::BufReader::new(stdout);
                for line in reader.lines() {
                    if let Ok(line) = line {
                        if !line.trim().is_empty() {
                            println!("{}", line);
                        }
                    } else {
                        break;
                    }
                }
            }
            
            let _ = child.wait();
        }
        Err(e) => eprintln!("Failed to run plugin: {}", e),
    }
}

fn run_python_script(script_path: &std::path::Path, args: &[String]) {
    use std::process::Command;
    
    let mut cmd = Command::new("python3");
    cmd.arg(script_path)
       .args(args)
       .stdin(std::process::Stdio::piped())
       .stdout(std::process::Stdio::piped())
       .stderr(std::process::Stdio::piped());
    
    match cmd.output() {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            
            print!("{}", stdout);
            if !stderr.is_empty() {
                eprint!("{}", stderr);
            }
            
            let exit_code = output.status.code().unwrap_or(-1);
            if exit_code != 0 {
                eprintln!("Python plugin exited with code: {}", exit_code);
            }
        }
        Err(e) => eprintln!("Failed to run Python plugin: {}", e),
    }
}

fn compile_and_run_rust_plugin(plugin_dir: &std::path::Path, entrypoint: &str, args: &[String]) {
    use std::process::Command;
    
    println!("Attempting to compile Rust plugin...");
    
    let status = Command::new("cargo")
        .current_dir(plugin_dir)
        .arg("build")
        .arg("--release")
        .output();
    
    match status {
        Ok(output) => {
            if output.status.success() {
                println!("Plugin compiled successfully!\n");
                // Find the binary
                let release_dir = plugin_dir.join("target/release");
                if let Ok(entries) = std::fs::read_dir(&release_dir) {
                    for entry in entries.flatten() {
                        let binary_path = release_dir.join(entry.file_name());
                        if binary_path.exists() {
                            run_plugin_binary(&binary_path, args);
                            return;
                        }
                    }
                }
                eprintln!("Could not find compiled binary");
            } else {
                eprintln!("Compilation failed:");
                eprintln!("{}", String::from_utf8_lossy(&output.stderr));
            }
        }
        Err(e) => eprintln!("Failed to run cargo: {}", e),
    }
}

fn doctor_plugin(plugins_dir: &std::path::Path, plugin: &str) {
    let parts: Vec<&str> = plugin.split('/').collect();
    if parts.len() != 2 {
        eprintln!("Error: Plugin format should be category/plugin_name");
        return;
    }
    let category = parts[0];
    let name = parts[1];
    
    let plugin_dir = plugins_dir.join(category).join(name);
    let manifest_path = plugin_dir.join("manifest.toml");
    
    if !manifest_path.exists() {
        eprintln!("Error: Plugin manifest not found at {:?}", manifest_path);
        return;
    }
    
    println!("=== Doctor check for: {}/{} ===\n", category, name);
    
    let manifest_content = std::fs::read_to_string(&manifest_path).expect("Failed to read manifest");
    let manifest: toml::Value = manifest_content.parse().expect("Failed to parse manifest");
    
    let name = manifest.get("name").and_then(|v| v.as_str()).unwrap_or("unknown");
    let version = manifest.get("version").and_then(|v| v.as_str()).unwrap_or("unknown");
    let language = manifest.get("language").and_then(|v| v.as_str()).unwrap_or("unknown");
    let category_m = manifest.get("category").and_then(|v| v.as_str()).unwrap_or("unknown");
    let description = manifest.get("description").and_then(|v| v.as_str()).unwrap_or("");
    
    println!("name: {}", name);
    println!("version: {}", version);
    println!("language: {}", language);
    println!("category: {}", category_m);
    if !description.is_empty() {
        println!("description: {}", description);
    }
    
    // Check entrypoint
    let entrypoint = manifest.get("entrypoint").and_then(|v| v.as_str());
    println!("\n[entrypoint]");
    match &entrypoint {
        Some(ep) => {
            let ep_path = plugin_dir.join(ep);
            if ep_path.exists() {
                println!("{} ✓", ep);
            } else {
                println!("{} ✗ (not found)", ep);
            }
        }
        None => println!("not specified ✗"),
    }
    
    // Check for doctor command
    let doctor_cmd = manifest.get("doctor_cmd").and_then(|v| v.as_str());
    println!("\n[doctor command]");
    match &doctor_cmd {
        Some(cmd) => {
            let cmd_path = plugin_dir.join(cmd);
            if cmd_path.exists() {
                println!("{} ✓", cmd);
                // Run doctor script
                run_doctor_script(&plugin_dir, cmd);
            } else {
                println!("{} ✗ (not found)", cmd);
            }
        }
        None => println!("not specified (optional)"),
    }
    
    // Check source files
    println!("\n[source files]");
    let has_rust = plugin_dir.join("main.rs").exists();
    let has_go = plugin_dir.join("main.go").exists();
    let has_python = plugin_dir.join("run.py").exists();
    println!("  Rust (main.rs): {}", if has_rust { "found" } else { "not found" });
    println!("  Go (main.go): {}", if has_go { "found" } else { "not found" });
    println!("  Python (run.py): {}", if has_python { "found" } else { "not found" });
    
    println!("\n=== Doctor check complete ===");
}

fn run_doctor_script(plugin_dir: &std::path::Path, cmd: &str) {
    use std::process::Command;
    
    let script_path = plugin_dir.join(cmd);
    
    match Command::new(&script_path)
        .current_dir(plugin_dir)
        .output()
    {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            
            if !stdout.is_empty() {
                println!("  Output: {}", stdout);
            }
            if !stderr.is_empty() {
                eprintln!("  Errors: {}", stderr);
            }
            
            let code = output.status.code().unwrap_or(-1);
            println!("  Exit code: {}", code);
            
            if code == 0 {
                println!("  Doctor check PASSED");
            } else {
                println!("  Doctor check FAILED");
            }
        }
        Err(e) => {
            eprintln!("  Failed to run doctor: {}", e);
            println!("  Doctor check FAILED ✗ (could not execute)");
        }
    }
}

fn auto_mode(plugins_dir: &std::path::Path, target: &str, flag_format: Option<&str>) {
    println!("=== IMI Auto Mode ===\n");
    println!("Target: {}\n", target);
    
    let is_url = target.starts_with("http://") || target.starts_with("https://");
    let is_file = std::path::Path::new(target).exists();
    
    println!("Target analysis:");
    println!("  - URL detected: {}", is_url);
    println!("  - File exists: {}", is_file);
    
    if is_url {
        println!("Would auto-detect: web plugin for URL targets");
    } else if is_file {
        if let Ok(data) = std::fs::read(target) {
            if data.len() >= 4 && data[0..4] == [0x7f, b'E', b'L', b'F'] {
                println!("Would auto-detect: ELF binary - pwn plugin");
            } else {
                println!("Would auto-detect: file analysis - triage plugin");
            }
        }
    } else {
        eprintln!("Could not determine target type");
    }
}