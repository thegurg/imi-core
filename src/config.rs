//! Configuration Module
//! Flexible configuration system for imi-core

use std::path::PathBuf;
use std::io::Write;
use serde::Deserialize;

/// Global IMI configuration
#[derive(Debug, Deserialize, Clone, Default)]
pub struct Config {
    /// Default plugins directory
    #[serde(default = "default_plugins_dir_fn")]
    pub plugins_dir: PathBuf,

    /// Default timeout for plugin execution (seconds)
    #[serde(default)]
    pub default_timeout: u64,

    /// Default number of threads for parallel plugins
    #[serde(default)]
    pub default_threads: u32,

    /// Whether to auto-run doctor check on plugin install
    #[serde(default)]
    pub doctor_on_install: bool,

    /// Whether to show progress bars
    #[serde(default)]
    pub show_progress: bool,
}

/// Default values functions for serde
fn default_plugins_dir_fn() -> PathBuf {
    dirs::home_dir()
        .map(|h| h.join(".imi").join("plugins"))
        .unwrap_or_else(|| PathBuf::from(".imi/plugins"))
}

fn default_timeout() -> u64 {
    300 // 5 minutes
}

fn default_threads() -> u32 {
    4
}

fn default_doctor_on_install() -> bool {
    true
}

fn default_show_progress() -> bool {
    true
}

/// Load configuration from default location (~/.imi/config.toml)
pub fn load_config() -> Result<Config, String> {
    let config_path = dirs::home_dir()
        .map(|h| h.join(".imi").join("config.toml"))
        .unwrap_or_else(|| PathBuf::from("~/.imi/config.toml"));

    if config_path.exists() {
        let content = std::fs::read_to_string(&config_path)
            .map_err(|e| format!("Failed to read config: {}", e))?;
        let config: Config = toml::from_str(&content)
            .map_err(|e| format!("Failed to parse config: {}", e))?;
        Ok(config)
    } else {
        // Return default config
        Ok(Config::default())
    }
}

/// Per-plugin configuration (from manifest.toml + optional config file)
#[derive(Debug, Deserialize, Clone)]
pub struct PluginConfig {
    /// Plugin name
    pub plugin: String,

    /// Override default timeout (seconds)
    #[serde(default)]
    pub timeout: Option<u64>,

    /// Override default threads
    #[serde(default)]
    pub threads: Option<u32>,

    /// Custom environment variables
    #[serde(default)]
    pub env: Option<Vec<(String, String)>>,

    /// Custom working directory (relative to plugin dir)
    #[serde(default)]
    pub workdir: Option<String>,
}

/// Merge plugin config with global config
pub fn merge_config(global: &Config, plugin: &PluginConfig) -> Config {
    // Start with global config (Default derived)
    let mut merged = global.clone();

    // Apply plugin-specific overrides
    if let Some(timeout) = &plugin.timeout {
        merged.default_timeout = *timeout;
    }

    if let Some(threads) = &plugin.threads {
        merged.default_threads = *threads;
    }

    merged
}

/// Get config for a specific plugin
pub fn get_plugin_config(config: &Config, plugin_name: &str) -> PluginConfig {
    // Try to read plugin-specific config
    let config_path = format!("{}/config.yaml", plugin_name);

    if std::path::Path::new(&config_path).exists() {
        let content = std::fs::read_to_string(&config_path)
            .unwrap_or_default();
        // Simple YAML parsing fallback - return default if fails
        PluginConfig {
            plugin: plugin_name.to_string(),
            timeout: None,
            threads: None,
            env: None,
            workdir: None,
        }
    } else {
        PluginConfig {
            plugin: plugin_name.to_string(),
            timeout: None,
            threads: None,
            env: None,
            workdir: None,
        }
    }
}

impl Config {
    /// Get plugins directory path
    pub fn plugins_dir(&self) -> &PathBuf {
        &self.plugins_dir
    }
}