//! # imi-module-api — Contract types for imi-core modules
//!
//! This crate defines the versioned contract between the imi-core kernel and
//! its out-of-process modules. A module is compatible only if it obeys the
//! manifest, input/output schema, and execution rules defined here.
//!
//! The contract is adapted from the `grass-module-api` contract (grass project,
//! also by the same author), extended with multi-language and streaming support.
//!
//! ## Execution model
//! - A module is a separate process.
//! - The kernel writes one JSON `ModuleInput` to the module's stdin.
//! - The module writes exactly one JSON `ModuleOutput` to stdout.
//! - `stderr` is for diagnostic logs, never for results.
//! - The kernel enforces timeout, output limits, and schema validation.
//! - Optional streaming: modules may emit `StreamEvent` JSONL lines before the
//!   final `ModuleOutput` to report log/progress/finding events in real time.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The contract version supported by this kernel.
pub const CONTRACT_VERSION: &str = "1.0";

/// Maximum stdout/stderr bytes a module may emit (1 MiB).
pub const DEFAULT_MAX_OUTPUT_BYTES: u64 = 1_048_576;

/// Default module timeout in milliseconds (30 seconds).
pub const DEFAULT_TIMEOUT_MS: u64 = 30_000;

// ---------------------------------------------------------------------------
// Module classification
// ---------------------------------------------------------------------------

/// The kind of work a module performs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModuleType {
    /// Security configuration audit (defensive).
    Audit,
    /// File / artifact triage and analysis.
    Triage,
    /// Network reconnaissance and discovery.
    Recon,
    /// Digital forensics and artifact extraction.
    Forensic,
    /// Web application reconnaissance.
    Web,
    /// CTF / offensive security tooling.
    Ctf,
    /// Self-hosted utility or general-purpose tool.
    Utility,
    /// ML/statistical analytics and classification.
    Analytics,
}

/// Execution mode. MVP implements only `Check`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Check,
    /// Reserved for future safe application of changes.
    DryRun,
    /// Reserved for future explicit remediation.
    Apply,
    #[serde(other)]
    Unknown,
}

/// Module execution status.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModuleStatus {
    Ok,
    Warning,
    Error,
    Skipped,
}

/// Finding severity.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

// ---------------------------------------------------------------------------
// Manifest
// ---------------------------------------------------------------------------

/// Declares where a module is supported.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SupportedTarget {
    pub os: String,
    #[serde(default)]
    pub distro: Option<String>,
    #[serde(default)]
    pub versions: Vec<String>,
    #[serde(default)]
    pub roles: Vec<String>,
}

/// Declares the privileges a module requires.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Privileges {
    #[serde(default)]
    pub required: bool,
    #[serde(default = "default_privilege_mode")]
    pub mode: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub paths_read: Vec<String>,
    #[serde(default)]
    pub paths_write: Vec<String>,
    #[serde(default)]
    pub commands: Vec<String>,
}

fn default_privilege_mode() -> String {
    "unprivileged".to_string()
}

impl Default for Privileges {
    fn default() -> Self {
        Self {
            required: false,
            mode: default_privilege_mode(),
            capabilities: Vec::new(),
            paths_read: Vec::new(),
            paths_write: Vec::new(),
            commands: Vec::new(),
        }
    }
}

/// A module manifest — the machine-readable source of truth.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub contract_version: String,
    pub id: String,
    pub version: String,
    pub name: String,
    pub description: String,
    #[serde(rename = "type")]
    pub module_type: ModuleType,
    /// Relative path to the executable/script inside the module directory.
    pub entrypoint: String,

    /// Human-friendly category (defaults to module_type string).
    #[serde(default)]
    pub category: Option<String>,
    /// Implementation language (rust, go, python, shell, any).
    #[serde(default = "default_language")]
    pub language: String,

    #[serde(default)]
    pub supported_targets: Vec<SupportedTarget>,
    #[serde(default)]
    pub privileges: Privileges,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default)]
    pub tags: Vec<String>,

    /// imi-core extensions: build/doctor/install hooks.
    #[serde(default)]
    pub build_cmd: Option<String>,
    #[serde(default)]
    pub doctor_cmd: Option<String>,
    #[serde(default)]
    pub installer_cmd: Option<String>,
    /// Optional runner adapter (native, container, nix).
    #[serde(default = "default_runner")]
    pub runner: String,
    /// Optional SHA-256 of the entrypoint for integrity verification (T6).
    #[serde(default)]
    pub entrypoint_sha256: Option<String>,
    /// CLI arguments forwarded by the kernel (imi-core convention).
    #[serde(default)]
    pub args: Vec<String>,
}

fn default_language() -> String {
    "any".to_string()
}

fn default_runner() -> String {
    "native".to_string()
}

fn default_timeout_ms() -> u64 {
    DEFAULT_TIMEOUT_MS
}

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

/// Target description passed to modules.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Target {
    pub os: String,
    #[serde(default)]
    pub distro: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub profile: Option<String>,
    /// imi-core extension: the concrete target of the run (URL, file path, host).
    #[serde(default)]
    pub value: Option<String>,
    /// imi-core extension: flag regex for CTF-style modules.
    #[serde(default)]
    pub flag_regex: Option<String>,
}

/// Execution limits sent to modules.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Limits {
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default = "default_max_output_bytes")]
    pub max_output_bytes: u64,
}

fn default_max_output_bytes() -> u64 {
    DEFAULT_MAX_OUTPUT_BYTES
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            timeout_ms: default_timeout_ms(),
            max_output_bytes: default_max_output_bytes(),
        }
    }
}

/// The single JSON object written by the kernel to module stdin.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModuleInput {
    pub contract_version: String,
    pub module_id: String,
    pub mode: Mode,
    pub target: Target,
    #[serde(default)]
    pub config: serde_json::Value,
    #[serde(default)]
    pub limits: Limits,
}

// ---------------------------------------------------------------------------
// Output
// ---------------------------------------------------------------------------

/// Observed evidence for a finding. Never contains secrets.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Evidence {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub observed: Option<String>,
    #[serde(flatten, default)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Remediation metadata (MVP is audit-only).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Remediation {
    #[serde(default)]
    pub supported: bool,
    #[serde(default = "default_remediation_kind")]
    pub kind: String,
}

fn default_remediation_kind() -> String {
    "none".to_string()
}

impl Default for Remediation {
    fn default() -> Self {
        Self {
            supported: false,
            kind: default_remediation_kind(),
        }
    }
}

/// A single security finding.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Finding {
    pub id: String,
    pub severity: Severity,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub evidence: Option<Evidence>,
    #[serde(default)]
    pub expected: Option<String>,
    #[serde(default)]
    pub actual: Option<String>,
    /// What to do about it. Required for audit findings; optional for CTF/triage.
    #[serde(default)]
    pub recommendation: Option<String>,
    #[serde(default)]
    pub remediation: Remediation,
    #[serde(default)]
    pub references: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// A module-reported execution error.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModuleError {
    pub code: String,
    pub message: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub recoverable: bool,
}

/// The single JSON object written by a module to stdout.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModuleOutput {
    pub contract_version: String,
    pub module_id: String,
    #[serde(default)]
    pub module_version: Option<String>,
    pub status: ModuleStatus,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub findings: Vec<Finding>,
    #[serde(default)]
    pub errors: Vec<ModuleError>,
}

// ---------------------------------------------------------------------------
// Streaming extension (imi-core)
// ---------------------------------------------------------------------------

/// Optional JSONL stream events emitted before the final `ModuleOutput`.
/// This lets long-running modules report progress without breaking the
/// single-output contract — the kernel parses all lines and treats the last
/// valid `ModuleOutput` as the authoritative result.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum StreamEvent {
    Log { level: String, msg: String },
    Progress { percent: u8, msg: String },
    Finding { finding: Finding },
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Build a minimal input payload for a module.
pub fn build_input(module_id: &str, target: Target, config: serde_json::Value) -> ModuleInput {
    ModuleInput {
        contract_version: CONTRACT_VERSION.to_string(),
        module_id: module_id.to_string(),
        mode: Mode::Check,
        target,
        config,
        limits: Limits::default(),
    }
}

/// Build a minimal successful output.
pub fn build_output(module_id: &str, module_version: &str, status: ModuleStatus) -> ModuleOutput {
    ModuleOutput {
        contract_version: CONTRACT_VERSION.to_string(),
        module_id: module_id.to_string(),
        module_version: Some(module_version.to_string()),
        status,
        started_at: None,
        finished_at: None,
        findings: Vec::new(),
        errors: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_version_is_stable() {
        assert_eq!(CONTRACT_VERSION, "1.0");
    }

    #[test]
    fn input_roundtrip() {
        let input = build_input(
            "demo",
            Target {
                os: "linux".into(),
                distro: None,
                version: None,
                role: None,
                profile: None,
                value: Some("example.com".into()),
                flag_regex: None,
            },
            serde_json::json!({}),
        );
        let json = serde_json::to_string(&input).unwrap();
        let parsed: ModuleInput = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, input);
    }

    #[test]
    fn stream_event_serialization() {
        let event = StreamEvent::Progress {
            percent: 50,
            msg: "halfway".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("\"type\":\"progress\""));
    }
}
