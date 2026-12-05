//! Global configuration — inherited from imi-core's config module,
//! adapted for the workspace.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Global imi-core configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_modules_dir")]
    pub modules_dir: PathBuf,
    #[serde(default = "default_profiles_dir")]
    pub profiles_dir: PathBuf,
    #[serde(default = "default_timeout_ms")]
    pub default_timeout_ms: u64,
    #[serde(default = "default_max_output_bytes")]
    pub max_output_bytes: u64,
    #[serde(default = "default_true")]
    pub doctor_on_install: bool,
    #[serde(default = "default_true")]
    pub show_progress: bool,
}

fn default_modules_dir() -> PathBuf {
    crate::default_modules_dir()
}
fn default_profiles_dir() -> PathBuf {
    crate::default_profiles_dir()
}
fn default_timeout_ms() -> u64 {
    30_000
}
fn default_max_output_bytes() -> u64 {
    1_048_576
}
fn default_true() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            modules_dir: default_modules_dir(),
            profiles_dir: default_profiles_dir(),
            default_timeout_ms: default_timeout_ms(),
            max_output_bytes: default_max_output_bytes(),
            doctor_on_install: true,
            show_progress: true,
        }
    }
}

/// Load config from ~/.imi/config.toml, falling back to defaults.
pub fn load_config() -> Result<Config, String> {
    let path = dirs::home_dir()
        .map(|h| h.join(".imi").join("config.toml"))
        .ok_or_else(|| "could not resolve home directory".to_string())?;

    if !path.exists() {
        return Ok(Config::default());
    }

    let content =
        std::fs::read_to_string(&path).map_err(|e| format!("failed to read config: {e}"))?;
    toml::from_str(&content).map_err(|e| format!("failed to parse config: {e}"))
}
