//! Module discovery — scans directory trees for manifests.
//! Ported from grass-core::registry, extended to accept both manifest.json
//! and manifest.toml and to support category/module directory layouts.

use anyhow::Context;
use imi_module_api::Manifest;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// A discovered module with its manifest and source directory.
#[derive(Debug, Clone)]
pub struct DiscoveredModule {
    pub manifest_path: PathBuf,
    pub module_dir: PathBuf,
    pub manifest: Manifest,
}

/// Discover all valid modules under `modules_dir` (up to depth 4).
///
/// Both `manifest.json` and `manifest.toml` are recognized. Invalid manifests
/// cause the whole discovery to fail with a descriptive error, matching the
/// grass contract rule that a malformed manifest must be reported, not ignored.
pub fn discover_modules(modules_dir: impl AsRef<Path>) -> anyhow::Result<Vec<DiscoveredModule>> {
    let mut modules = Vec::new();
    if !modules_dir.as_ref().exists() {
        return Ok(modules);
    }

    for entry in WalkDir::new(modules_dir.as_ref()).max_depth(4) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }

        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();
        let is_manifest = file_name == "manifest.json" || file_name == "manifest.toml";
        if !is_manifest {
            continue;
        }

        let manifest_path = entry.path().to_path_buf();
        let content = fs::read_to_string(&manifest_path)
            .with_context(|| format!("failed to read {}", manifest_path.display()))?;

        let manifest: Manifest = if file_name == "manifest.json" {
            serde_json::from_str(&content)
                .with_context(|| format!("failed to parse {}", manifest_path.display()))?
        } else {
            toml::from_str(&content)
                .with_context(|| format!("failed to parse {}", manifest_path.display()))?
        };

        let validation_errors = crate::validate::validate_manifest(&manifest);
        if !validation_errors.is_empty() {
            let msg = validation_errors
                .iter()
                .map(|e| format!("{}: {}", e.code, e.message))
                .collect::<Vec<_>>()
                .join("; ");
            anyhow::bail!("invalid manifest {}: {}", manifest_path.display(), msg);
        }

        let module_dir = manifest_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| modules_dir.as_ref().to_path_buf());

        modules.push(DiscoveredModule {
            manifest_path,
            module_dir,
            manifest,
        });
    }

    modules.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    Ok(modules)
}

/// Find a single module by id.
pub fn find_module(
    modules_dir: impl AsRef<Path>,
    id: &str,
) -> anyhow::Result<Option<DiscoveredModule>> {
    Ok(discover_modules(modules_dir)?
        .into_iter()
        .find(|m| m.manifest.id == id))
}
