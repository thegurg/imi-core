//! # imi-kernel — Core engine for imi-core
//!
//! Ported and extended from the `grass-core` crate (grass project, same author).
//! Provides module discovery, validation, execution, reporting, and profiles.

pub mod audit;
pub mod config;
pub mod integrity;
pub mod profiles;
pub mod redact;
pub mod registry;
pub mod registry_index;
pub mod report;
pub mod runner;
pub mod sandbox;
pub mod templating;
pub mod validate;

pub use audit::{
    run_scan, run_scan_with_progress, run_scan_with_progress_cancellable, ScanOptions,
};
pub use config::{load_config, Config};
pub use integrity::verify_module;
pub use profiles::{ModuleProfileConfig, Profile};
pub use registry::{discover_modules, find_module, DiscoveredModule};
pub use registry_index::{is_registry_id, resolve_path, RegistryEntry, RegistryIndex};
pub use report::{ModuleReport, ScanEvent, ScanReport, Summary};
pub use runner::{
    default_registry, run_module, BubblewrapRunner, ContainerRunner, Execution, NativeRunner,
    NixRunner, RunOptions, RunnerAdapter, RunnerRegistry,
};
pub use validate::{validate_manifest, validate_output, ValidationError};

use std::path::PathBuf;

/// Default modules directory (~/.imi/modules).
pub fn default_modules_dir() -> PathBuf {
    dirs::home_dir()
        .map(|h| h.join(".imi").join("modules"))
        .unwrap_or_else(|| PathBuf::from("modules"))
}

/// Default profiles directory (~/.imi/profiles).
pub fn default_profiles_dir() -> PathBuf {
    dirs::home_dir()
        .map(|h| h.join(".imi").join("profiles"))
        .unwrap_or_else(|| PathBuf::from("profiles"))
}

/// Initialize imi-core system directories.
pub fn init() -> Result<(), String> {
    let home = dirs::home_dir()
        .map(|h| h.to_string_lossy().to_string())
        .unwrap_or_default();
    for dir in [
        format!("{}/.imi", home),
        format!("{}/.imi/modules", home),
        format!("{}/.imi/profiles", home),
        format!("{}/.imi/logs", home),
    ] {
        let _ = std::fs::create_dir_all(dir);
    }
    Ok(())
}
