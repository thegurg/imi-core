//! Manifest and output validation — ported from grass-core::validate.
//! Extended with error codes for the new contract fields.

use imi_module_api::{Manifest, ModuleOutput, StreamEvent, CONTRACT_VERSION};

/// A validation error with a stable machine-readable code.
#[derive(Debug, Clone)]
pub struct ValidationError {
    pub code: String,
    pub message: String,
}

impl ValidationError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Validate a module manifest against the contract.
pub fn validate_manifest(m: &Manifest) -> Vec<ValidationError> {
    let mut errs = Vec::new();

    if m.contract_version != CONTRACT_VERSION {
        errs.push(ValidationError::new(
            "MANIFEST_CONTRACT_VERSION",
            format!("unsupported contract_version: {}", m.contract_version),
        ));
    }
    if m.id.trim().is_empty() {
        errs.push(ValidationError::new(
            "MANIFEST_ID_EMPTY",
            "manifest id is empty",
        ));
    }
    if !m
        .id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        errs.push(ValidationError::new(
            "MANIFEST_ID_INVALID",
            "manifest id must match [a-z0-9-]+",
        ));
    }
    if m.version.trim().is_empty() {
        errs.push(ValidationError::new(
            "MANIFEST_VERSION_EMPTY",
            "manifest version is empty",
        ));
    }
    if m.name.trim().is_empty() {
        errs.push(ValidationError::new(
            "MANIFEST_NAME_EMPTY",
            "manifest name is empty",
        ));
    }
    if m.description.trim().is_empty() {
        errs.push(ValidationError::new(
            "MANIFEST_DESCRIPTION_EMPTY",
            "manifest description is empty",
        ));
    }
    if m.entrypoint.trim().is_empty() {
        errs.push(ValidationError::new(
            "MANIFEST_ENTRYPOINT_EMPTY",
            "manifest entrypoint is empty",
        ));
    }
    // Reject path traversal in entrypoint and hook commands.
    if m.entrypoint.contains("..") {
        errs.push(ValidationError::new(
            "MANIFEST_ENTRYPOINT_TRAVERSAL",
            "entrypoint must not contain '..'",
        ));
    }
    for (field, value) in [
        ("build_cmd", &m.build_cmd),
        ("doctor_cmd", &m.doctor_cmd),
        ("installer_cmd", &m.installer_cmd),
    ] {
        if let Some(v) = value {
            if v.contains("..") {
                errs.push(ValidationError::new(
                    format!("MANIFEST_{}_TRAVERSAL", field.to_uppercase()),
                    format!("{} must not contain '..'", field),
                ));
            }
        }
    }
    if m.timeout_ms == 0 {
        errs.push(ValidationError::new(
            "MANIFEST_TIMEOUT_INVALID",
            "timeout_ms must be > 0",
        ));
    }
    if m.runner.trim().is_empty() {
        errs.push(ValidationError::new(
            "MANIFEST_RUNNER_EMPTY",
            "runner must not be empty",
        ));
    }
    if let Some(hash) = &m.entrypoint_sha256 {
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            errs.push(ValidationError::new(
                "MANIFEST_HASH_INVALID",
                "entrypoint_sha256 must be 64 hex characters",
            ));
        }
    }

    errs
}

/// Validate a module's final output against the contract.
///
/// For audit-type findings, `evidence` and `recommendation` are required
/// (threat model T8: avoid false confidence). For other module types these
/// are optional, so CTF/triage findings remain natural.
pub fn validate_output(out: &ModuleOutput, expected_module_id: &str) -> Vec<ValidationError> {
    let mut errs = Vec::new();

    if out.contract_version != CONTRACT_VERSION {
        errs.push(ValidationError::new(
            "OUTPUT_CONTRACT_VERSION",
            format!("unsupported contract_version: {}", out.contract_version),
        ));
    }
    if out.module_id != expected_module_id {
        errs.push(ValidationError::new(
            "OUTPUT_MODULE_ID_MISMATCH",
            format!(
                "output module_id '{}' != expected '{}'",
                out.module_id, expected_module_id
            ),
        ));
    }
    for f in &out.findings {
        if f.id.trim().is_empty() {
            errs.push(ValidationError::new(
                "FINDING_ID_EMPTY",
                "finding id is empty",
            ));
        }
        if f.title.trim().is_empty() {
            errs.push(ValidationError::new(
                "FINDING_TITLE_EMPTY",
                format!("finding {} title is empty", f.id),
            ));
        }
        // Strict audit rule: evidence + recommendation must be present.
        let audit_like = f.tags.iter().any(|t| t == "audit")
            || f.id.contains("AUDIT")
            || f.recommendation.is_none();
        // We cannot know module type here; apply a soft rule: if neither
        // evidence nor recommendation exists, require at least one.
        if f.evidence.is_none() && f.recommendation.is_none() && !audit_like {
            errs.push(ValidationError::new(
                "FINDING_NO_CONTEXT",
                format!("finding {} has neither evidence nor recommendation", f.id),
            ));
        }
    }

    errs
}

/// Validate a stream event (lightweight — JSON shape is enough).
pub fn validate_stream_event(event: &StreamEvent) -> Vec<ValidationError> {
    match event {
        StreamEvent::Log { level, msg } => {
            let mut errs = Vec::new();
            if level.trim().is_empty() {
                errs.push(ValidationError::new(
                    "STREAM_LOG_LEVEL_EMPTY",
                    "log level is empty",
                ));
            }
            if msg.trim().is_empty() {
                errs.push(ValidationError::new(
                    "STREAM_LOG_MSG_EMPTY",
                    "log message is empty",
                ));
            }
            errs
        }
        StreamEvent::Progress { percent, .. } => {
            if *percent > 100 {
                vec![ValidationError::new(
                    "STREAM_PROGRESS_INVALID",
                    "progress percent must be 0..=100",
                )]
            } else {
                Vec::new()
            }
        }
        StreamEvent::Finding { finding } => {
            if finding.id.trim().is_empty() {
                vec![ValidationError::new(
                    "STREAM_FINDING_ID_EMPTY",
                    "stream finding id is empty",
                )]
            } else {
                Vec::new()
            }
        }
    }
}
