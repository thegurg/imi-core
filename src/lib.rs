//! imi-core - Modular Cybersecurity Kernel
//!
//! A modular, extensible cybersecurity framework with a Rust core and
//! plugins written in multiple languages (Rust, Go, Python).

pub mod config;
pub mod doctor;
pub mod manager;
pub mod protocol;
pub mod runner;

/// IMI Core version
pub const VERSION: &str = "0.1.0";

/// Initialize imi-core system
pub fn init() -> Result<(), String> {
    use std::path::PathBuf;

    // Create base directories
    if let Some(home) = dirs::home_dir() {
        let dirs_to_create = [
            format!("{}/.imi", home.display()),
            format!("{}/.imi/plugins", home.display()),
            format!("{}/.imi/logs", home.display()),
        ];

        for dir in &dirs_to_create {
            let _ = std::fs::create_dir_all(dir);
        }
    }

    println!("IMI Core {} initialized", VERSION);
    println!("Plugins directory: ~/.imi/plugins");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init() {
        let result = init();
        assert!(result.is_ok(), "init() should succeed");
    }

    #[test]
    fn test_version() {
        assert_eq!(VERSION, "0.1.0");
    }
}