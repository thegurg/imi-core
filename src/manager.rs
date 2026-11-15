//! Plugin Manager Module
//! Operations: install, remove, list, doctor, run

use std::path::PathBuf;
use std::process::Command;
use std::io::BufRead;

use crate::doctor::DoctorResult;
use crate::protocol::{PluginMessage, PluginOptions};

/// Manifest structure from plugin's manifest.toml
#[derive(Debug, serde::Deserialize)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    pub category: String,
    pub description: String,
    pub language: String,
    #[serde(default)]
    pub build_cmd: Option<String>,
    pub entrypoint: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub doctor_cmd: Option<String>,
    #[serde(default)]
    pub installer_cmd: Option<String>,
}

/// Manager for plugin operations: install, remove, list, doctor, run
pub struct PluginManager {
    /// Path to plugins directory (default: ~/.imi/plugins)
    plugins_dir: PathBuf,
}

impl PluginManager {
    /// Create new manager with custom plugins directory
    pub fn new(plugins_dir: PathBuf) -> Self {
        // Ensure directory exists
        let _ = std::fs::create_dir_all(&plugins_dir);
        PluginManager { plugins_dir }
    }

    /// Default plugins directory (~/.imi/plugins)
    pub fn default_manager() -> Self {
        let home = dirs::home_dir()
            .map(|h| h.to_string_lossy().to_string())
            .unwrap_or_else(|| ".".to_string());
        let dir = format!("{}/.imi/plugins", home);
        PluginManager::new(PathBuf::from(dir))
    }

    /// List all installed plugins
    pub fn list_plugins(&self) -> Vec<PluginManifest> {
        let mut plugins = Vec::new();

        if let Ok(entries) = std::fs::read_dir(&self.plugins_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let manifest_path = path.join("manifest.toml");

                if manifest_path.exists() {
                    if let Ok(content) = std::fs::read_to_string(&manifest_path) {
                        if let Ok(manifest) = toml::from_str::<PluginManifest>(&content) {
                            plugins.push(manifest);
                        }
                    }
                }
            }
        }

        plugins.sort_by(|a, b| a.name.cmp(&b.name));
        plugins
    }

    /// List plugins filtered by category
    pub fn list_by_category(&self, category: &str) -> Vec<PluginManifest> {
        self.list_plugins()
            .into_iter()
            .filter(|p| p.category == category)
            .collect()
    }

    /// Install a plugin from Git URL or local path
    pub fn install(&mut self, source: &str) -> Result<(), String> {
        if source.starts_with("http://")
            || source.starts_with("https://")
            || source.starts_with("git@")
            || source.starts_with("git://")
        {
            self.install_from_git(source)
        } else {
            self.install_from_local(source)
        }
    }

    /// Install from Git URL
    fn install_from_git(&mut self, git_url: &str) -> Result<(), String> {
        println!("Cloning from: {}", git_url);

        // Extract repo name from URL
        let repo_name = git_url
            .split('/')
            .last()
            .unwrap_or("plugin")
            .trim_end_matches(".git")
            .to_string();

        let target_dir = self.plugins_dir.join(&repo_name);

        // Remove if exists
        let _ = std::fs::remove_dir_all(&target_dir);

        // Clone git repo
        let output = Command::new("git")
            .args(&["clone", git_url, target_dir.to_str().unwrap()])
            .output();

        match output {
            Ok(output) => {
                if output.status.success() {
                    println!("Successfully cloned plugin to: {:?}", target_dir);
                    self.post_install_setup(&target_dir)?;
                    Ok(())
                } else {
                    let err = String::from_utf8_lossy(&output.stderr);
                    Err(format!("Git clone failed: {}", err))
                }
            }
            Err(e) => Err(format!("Failed to execute git: {}", e)),
        }
    }

    /// Install from local path (copy directory)
    fn install_from_local(&mut self, local_path: &str) -> Result<(), String> {
        let source_path = std::path::Path::new(local_path);

        if !source_path.exists() {
            return Err(format!("Path does not exist: {}", local_path));
        }

        let file_name = source_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        let target_dir = self.plugins_dir.join(&file_name);

        // Remove if exists
        let _ = std::fs::remove_dir_all(&target_dir);

        // Copy directory
        copy_dir_all(source_path, &target_dir).map_err(|e| format!("Failed to copy: {}", e))?;

        println!("Plugin copied to: {:?}", target_dir);
        self.post_install_setup(&target_dir)?;

        Ok(())
    }

    /// Post-installation: run build_cmd, validate manifest, etc.
    fn post_install_setup(&self, plugin_dir: &std::path::Path) -> Result<(), String> {
        let manifest_path = plugin_dir.join("manifest.toml");

        if !manifest_path.exists() {
            return Err("manifest.toml not found after installation".to_string());
        }

        // Parse manifest
        let content = std::fs::read_to_string(&manifest_path).map_err(|e| format!("Failed to read manifest: {}", e))?;
        let _manifest: PluginManifest = toml::from_str(&content).map_err(|e| format!("Failed to parse manifest: {}", e))?;

        // Run build command if specified
        if let Some(build_cmd) = &_manifest.build_cmd {
            println!("Running build: {}", build_cmd);
            let output = Command::new("sh")
                .arg("-c")
                .arg(build_cmd)
                .current_dir(plugin_dir)
                .output();

            match output {
                Ok(output) => {
                    if output.status.success() {
                        println!("Build completed successfully");
                    } else {
                        let err = String::from_utf8_lossy(&output.stderr);
                        eprintln!("Build warning: {}", err);
                    }
                }
                Err(e) => eprintln!("Failed to run build command: {}", e),
            }
        }

        // Run installer if specified
        if let Some(installer_cmd) = &_manifest.installer_cmd {
            println!("Running installer: {}", installer_cmd);
            let output = Command::new("sh")
                .arg("-c")
                .arg(installer_cmd)
                .current_dir(plugin_dir)
                .output();

            match output {
                Ok(output) => {
                    if output.status.success() {
                        println!("Installer completed successfully");
                    } else {
                        let err = String::from_utf8_lossy(&output.stderr);
                        eprintln!("Installer warning: {}", err);
                    }
                }
                Err(e) => eprintln!("Failed to run installer: {}", e),
            }
        }

        Ok(())
    }

    /// Remove installed plugin
    pub fn remove(&mut self, plugin_spec: &str) -> Result<(), String> {
        // Parse "category/plugin_name" or just "plugin_name"
        let parts: Vec<&str> = plugin_spec.split('/').collect();
        let plugin_name = if parts.len() == 2 {
            parts[1].to_string()
        } else {
            parts[0].to_string()
        };

        let target_dir = self.plugins_dir.join(&plugin_name);

        if target_dir.exists() {
            let _ = std::fs::remove_dir_all(&target_dir);
            println!("Plugin removed: {}", plugin_spec);
            Ok(())
        } else {
            Err(format!("Plugin not found: {}", plugin_spec))
        }
    }

    /// Run a installed plugin with target
    pub fn run(&self, category: &str, plugin_name: &str, target: &str, flag_format: Option<&str>, options: &[String]) -> Result<(), String> {
        let plugin_dir = self.plugins_dir.join(category).join(plugin_name);
        let manifest_path = plugin_dir.join("manifest.toml");

        if !manifest_path.exists() {
            return Err(format!("Plugin manifest not found at {:?}", manifest_path));
        }

        // Parse manifest
        let content = std::fs::read_to_string(&manifest_path).map_err(|e| format!("Failed to read manifest: {}", e))?;
        let manifest: PluginManifest = toml::from_str(&content).map_err(|e| format!("Failed to parse manifest: {}", e))?;

        println!("=== Running plugin: {}/{} ===", category, plugin_name);
        println!("Language: {}", manifest.language);
        println!("Target: {}", target);

        // Build plugin arguments
        let mut plugin_args: Vec<String> = vec![target.to_string()];

        // Add args from manifest
        for arg in &manifest.args {
            plugin_args.push(arg.clone());
        }

        // Add extra options
        for opt in options {
            plugin_args.push(opt.clone());
        }

        // Add flag format if provided
        if let Some(ff) = flag_format {
            plugin_args.push(ff.to_string());
        }

        println!("Entrypoint: {}", manifest.entrypoint);
        println!("Args: {:?}\n", plugin_args);

        // Execute plugin based on language
        execute_plugin(&plugin_dir, &manifest.language, &manifest.entrypoint, &plugin_args)
    }

    /// Run doctor check on plugin
    pub fn doctor(&self, category: &str, plugin_name: &str) -> Result<DoctorResult, String> {
        let plugin_dir = self.plugins_dir.join(category).join(plugin_name);
        Ok(DoctorResult::check(&plugin_dir))
    }
}

/// Copy directory all (recursive)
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

/// Execute a plugin based on its language
fn execute_plugin(plugin_dir: &std::path::Path, language: &str, entrypoint: &str, args: &[String]) -> Result<(), String> {
    match language {
        "rust" => execute_rust_plugin(plugin_dir, entrypoint, args),
        "go" => execute_go_plugin(plugin_dir, entrypoint, args),
        "python" => execute_python_plugin(plugin_dir, entrypoint, args),
        _ => Err(format!("Unsupported language: {}", language)),
    }
}

/// Execute Rust plugin (run pre-compiled binary)
fn execute_rust_plugin(plugin_dir: &std::path::Path, entrypoint: &str, args: &[String]) -> Result<(), String> {
    let binary_path = plugin_dir.join(entrypoint);

    if binary_path.exists() {
        run_plugin_binary(&binary_path, args)
    } else {
        // Try as binary name in PATH
        run_plugin_binary_by_name(entrypoint, args)
    }
}

/// Execute Go plugin
fn execute_go_plugin(plugin_dir: &std::path::Path, entrypoint: &str, args: &[String]) -> Result<(), String> {
    let binary_path = plugin_dir.join(entrypoint);

    if binary_path.exists() {
        run_plugin_binary(&binary_path, args)
    } else {
        Err(format!("Go plugin binary not found: {}", entrypoint))
    }
}

/// Execute Python plugin
fn execute_python_plugin(plugin_dir: &std::path::Path, entrypoint: &str, args: &[String]) -> Result<(), String> {
    let script_path = plugin_dir.join(entrypoint);

    if script_path.exists() {
        run_python_script(&script_path, args)
    } else {
        Err(format!("Python script not found: {}", entrypoint))
    }
}

/// Run a plugin binary with arguments
fn run_plugin_binary(binary_path: &std::path::Path, args: &[String]) -> Result<(), String> {
    use std::process::Command;

    let mut cmd = Command::new(binary_path);
    cmd.stdin(std::process::Stdio::piped())
       .stdout(std::process::Stdio::piped())
       .stderr(std::process::Stdio::piped());

    for arg in args {
        cmd.arg(arg);
    }

    match cmd.spawn() {
        Ok(mut child) => {
            // Read stdout line by line (JSONL format)
            if let Some(stdout) = child.stdout.take() {
                let reader = std::io::BufReader::new(stdout);

                for line in reader.lines() {
                    match line {
                        Ok(line) => {
                            if line.trim().is_empty() {
                                continue;
                            }
                            // Could parse PluginMessage here, but for now just let it pass
                        }
                        Err(_) => break,
                    }
                }
            }

            // Wait for process to finish
            let _ = child.wait();

            Ok(())
        }
        Err(e) => Err(format!("Failed to run plugin: {}", e)),
    }
}

/// Run Python script
fn run_python_script(script_path: &std::path::Path, args: &[String]) -> Result<(), String> {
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

            // Print stdout (JSONL from plugin)
            print!("{}", stdout);

            // Print stderr if any
            if !stderr.is_empty() {
                eprint!("{}", stderr);
            }

            let exit_code = output.status.code().unwrap_or(-1);
            if exit_code != 0 {
                Err(format!("Python plugin exited with code: {}", exit_code))
            } else {
                Ok(())
            }
        }
        Err(e) => Err(format!("Failed to run Python plugin: {}", e)),
    }
}

/// Run plugin binary by name (search PATH)
#[allow(dead_code)]
pub fn run_plugin_binary_by_name(name: &str, args: &[String]) -> Result<(), String> {
    use std::process::Command;

    let mut cmd = Command::new(name);
    for arg in args {
        cmd.arg(arg);
    }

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
                Err(format!("Plugin '{}' exited with code: {}", name, exit_code))
            } else {
                Ok(())
            }
        }
        Err(e) => Err(format!("Failed to run plugin '{}': {}", name, e)),
    }
}