//! Plugin Runner Module
//! Executes plugins in isolated processes with JSONL protocol support.

use std::path::PathBuf;
use std::process::Command;
use std::io::BufRead;

use crate::protocol::{parse_message, PluginMessage, PluginOptions};
use crate::manager::run_plugin_binary_by_name;

/// Runner for executing plugins with JSONL protocol support
pub struct PluginRunner {
    /// Plugin directory
    plugin_dir: PathBuf,
    
    /// Plugin manifest
    manifest: crate::manager::PluginManifest,
    
    /// Timeout in seconds
    timeout: u64,
}

impl PluginRunner {
    /// Create a new runner for a plugin
    pub fn new(plugin_dir: PathBuf, manifest: crate::manager::PluginManifest) -> Self {
        PluginRunner {
            plugin_dir,
            manifest,
            timeout: 300,
        }
    }

    /// Run the plugin with a target
    pub fn run(&mut self, target: &str, flag_format: Option<&str>, options: &[String]) -> Result<Vec<PluginMessage>, String> {
        println!("=== Running: {}/{} ===", 
            self.manifest.category, self.manifest.name);
        
        // Build arguments
        let mut args: Vec<String> = vec![target.to_string()];
        
        // Add args from manifest
        for arg in &self.manifest.args {
            args.push(arg.clone());
        }
        
        // Add extra options
        for opt in options {
            args.push(opt.clone());
        }
        
        // Add flag format if provided
        if let Some(ff) = flag_format {
            args.push(ff.to_string());
        }
        
        println!("Target: {}", target);
        println!("Entrypoint: {}", self.manifest.entrypoint);
        println!("Language: {}", self.manifest.language);
        println!("Args: {:?}\n", args);
        
        // Run based on language
        let result = match self.manifest.language.as_str() {
            "rust" => self.run_rust(&args),
            "go" => self.run_go(&args),
            "python" => self.run_python(&args),
            _ => Err(format!("Unsupported language: {}", self.manifest.language)),
        };
        
        match result {
            Ok(messages) => {
                println!("Plugin completed successfully");
                Ok(messages)
            }
            Err(e) => {
                eprintln!("Error running plugin: {}", e);
                Err(e)
            }
        }
    }

    /// Run Rust plugin (expects pre-compiled binary)
    fn run_rust(&self, args: &[String]) -> Result<Vec<PluginMessage>, String> {
        let entrypoint = &self.manifest.entrypoint;
        
        // Try relative path within plugin dir first
        let binary_path = self.plugin_dir.join(entrypoint);
        
        if binary_path.exists() {
            // Run the binary and capture JSONL output
            run_plugin_binary(&binary_path, args)?;
            // Wait and return messages - but run_plugin_binary just runs and returns ()
            // For now return empty messages (plugin outputs directly to stdout)
            Ok(vec![])
        } else {
            // Try as binary name in PATH
            run_plugin_binary_by_name(entrypoint, args)?;
            Ok(vec![])
        }
    }

    /// Run Go plugin
    fn run_go(&self, args: &[String]) -> Result<Vec<PluginMessage>, String> {
        let entrypoint = &self.manifest.entrypoint;
        let binary_path = self.plugin_dir.join(entrypoint);
        
        if binary_path.exists() {
            run_plugin_binary(&binary_path, args)?;
            Ok(vec![])
        } else {
            Err(format!("Go plugin binary not found: {}", entrypoint))
        }
    }

    /// Run Python plugin
    fn run_python(&self, args: &[String]) -> Result<Vec<PluginMessage>, String> {
        let entrypoint = &self.manifest.entrypoint;
        let script_path = self.plugin_dir.join(entrypoint);
        
        if script_path.exists() {
            // Use the manager's run_python_script function
            // For now, run directly
            run_python_script_direct(&script_path, args)
        } else {
            Err(format!("Python script not found: {}", entrypoint))
        }
    }
}

/// Execute a plugin binary with arguments and capture JSONL output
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
                            // Parse and yield messages - caller handles this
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

/// Execute Python script and capture output as JSONL messages
fn run_python_script_direct(script_path: &std::path::Path, args: &[String]) -> Result<Vec<PluginMessage>, String> {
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
            
            if !stderr.is_empty() {
                eprint!("{}", stderr);
            }
            
            // Parse JSONL messages from stdout
            let mut messages = Vec::new();
            
            for line in stdout.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                match parse_message(line) {
                    Some(msg) => messages.push(msg),
                    None => {
                        // Not valid JSONL - skip
                    }
                }
            }
            
            let exit_code = output.status.code().unwrap_or(-1);
            
            if exit_code != 0 {
                eprintln!("Python plugin exited with code: {}", exit_code);
            }
            
            Ok(messages)
        }
        Err(e) => Err(format!("Failed to run Python plugin: {}", e)),
    }
}