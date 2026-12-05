//! Profile support — ported from grass-core::config.
//! Profiles are data-driven overlays that select and configure modules.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// A scan profile (desktop-baseline, server-baseline, etc.).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Profile {
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub target_role: String,
    #[serde(default)]
    pub target_os: Option<String>,
    #[serde(default)]
    pub target_distro: Option<String>,
    #[serde(default)]
    pub target_version: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub flag_regex: Option<String>,
    #[serde(default)]
    pub modules: BTreeMap<String, ModuleProfileConfig>,
}

/// Per-module configuration inside a profile.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModuleProfileConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub config: serde_json::Value,
    /// Extra CLI arguments for this module.
    #[serde(default)]
    pub args: Vec<String>,
}

fn default_enabled() -> bool {
    true
}

impl Profile {
    pub fn load(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let content = fs::read_to_string(path.as_ref())?;
        let profile: Profile = toml::from_str(&content)?;
        Ok(profile)
    }
}
