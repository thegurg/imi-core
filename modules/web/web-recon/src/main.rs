//! web-recon — web reconnaissance module for imi-core.
//! Reads one ModuleInput JSON from stdin, writes one ModuleOutput JSON to stdout.

use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Deserialize)]
struct ModuleInput {
    #[serde(default = "default_version")]
    contract_version: String,
    #[serde(default = "default_id")]
    module_id: String,
    #[serde(default)]
    target: Target,
}

#[derive(Debug, Deserialize, Default)]
struct Target {
    #[serde(default)]
    value: Option<String>,
    #[serde(default)]
    flag_regex: Option<String>,
}

fn default_version() -> String {
    "1.0".to_string()
}
fn default_id() -> String {
    "web-recon".to_string()
}

fn main() {
    let mut input = String::new();
    use std::io::Read;
    let _ = std::io::stdin().read_to_string(&mut input);

    let payload: ModuleInput = serde_json::from_str(&input).unwrap_or(ModuleInput {
        contract_version: default_version(),
        module_id: default_id(),
        target: Target::default(),
    });

    let mut findings: Vec<Value> = Vec::new();

    if let Some(value) = &payload.target.value {
        if value.starts_with("http://") || value.starts_with("https://") {
            findings.push(json!({
                "id": "WEB-001",
                "severity": "info",
                "title": "HTTP target identified",
                "evidence": {"observed": format!("target: {}", value)},
                "recommendation": "Run web vulnerability scanners against this target."
            }));
        } else {
            findings.push(json!({
                "id": "WEB-002",
                "severity": "low",
                "title": "Non-HTTP target received",
                "evidence": {"observed": format!("target: {}", value)},
                "recommendation": "Use a triage or forensic module for this target."
            }));
        }
    }

    if let Some(regex) = &payload.target.flag_regex {
        findings.push(json!({
            "id": "WEB-003",
            "severity": "info",
            "title": "Flag pattern supplied",
            "evidence": {"observed": format!("flag_regex: {}", regex)},
            "recommendation": "Use CTF modules to search for this pattern."
        }));
    }

    let output = json!({
        "contract_version": payload.contract_version,
        "module_id": payload.module_id,
        "module_version": "1.0.0",
        "status": "ok",
        "findings": findings,
        "errors": []
    });

    println!("{}", output);
}
