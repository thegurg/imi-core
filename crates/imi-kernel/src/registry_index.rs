//! Machine-readable module catalog (`modules/index.toml`).
//!
//! Enables `imi-core plugin install <id>` to resolve a registry id to a
//! concrete module path, either in a local mirror or a remote repository.

use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Catalog loaded from `modules/index.toml`.
#[derive(Debug, Clone, Deserialize)]
pub struct RegistryIndex {
    #[serde(default)]
    pub modules: Vec<RegistryEntry>,
}

/// One catalog entry.
#[derive(Debug, Clone, Deserialize)]
pub struct RegistryEntry {
    pub id: String,
    #[serde(default)]
    pub category: String,
    #[serde(rename = "type", default)]
    pub module_type: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub language: String,
    /// Path relative to the modules directory.
    pub path: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

impl RegistryIndex {
    /// Load a catalog from an explicit path.
    pub fn load(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path.as_ref())?;
        let index: Self = toml::from_str(&content)?;
        Ok(index)
    }

    /// Load `index.toml` from a modules directory.
    pub fn from_modules_dir(dir: impl AsRef<Path>) -> anyhow::Result<Self> {
        Self::load(dir.as_ref().join("index.toml"))
    }

    /// Find an entry by module id.
    pub fn find(&self, id: &str) -> Option<&RegistryEntry> {
        self.modules.iter().find(|e| e.id == id)
    }

    /// List all ids.
    pub fn ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.modules.iter().map(|e| e.id.clone()).collect();
        ids.sort();
        ids
    }
}

/// Resolve a registry id to a source directory under `registry_dir`.
pub fn resolve_path(registry_dir: &Path, id: &str) -> anyhow::Result<PathBuf> {
    let index = RegistryIndex::from_modules_dir(registry_dir)?;
    let entry = index.find(id).ok_or_else(|| {
        anyhow::anyhow!(
            "module '{}' not found in registry at {:?}",
            id,
            registry_dir
        )
    })?;
    let path = registry_dir.join(&entry.path);
    if !path.exists() {
        anyhow::bail!("registry entry '{}' points to missing path {:?}", id, path);
    }
    Ok(path)
}

/// True when `source` looks like a registry id rather than a path/URL.
pub fn is_registry_id(source: &str) -> bool {
    !source.contains('/')
        && !source.contains('\\')
        && !source.contains('.')
        && !source.contains('@')
        && !source.starts_with('~')
        && !source.is_empty()
}
