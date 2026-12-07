//! # imi-workflow — Sequential module orchestration
//!
//! Runs modules in a declared order, sharing findings between steps. Concept
//! inspired by Yakit workflows and nvox's artifact graph; implemented from
//! scratch on top of imi-core's contract.

use anyhow::{bail, Context, Result};
use imi_kernel::{discover_modules, redact::redact_findings};
use imi_module_api::{Limits, Mode, ModuleInput, ModuleStatus, Target, CONTRACT_VERSION};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

/// Workflow definition loaded from TOML.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Workflow {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub flag_regex: Option<String>,
    #[serde(default)]
    pub steps: Vec<Step>,
}

/// One step in a workflow.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Step {
    /// Module id to execute.
    pub module: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub config: Value,
}

fn default_enabled() -> bool {
    true
}

impl Workflow {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let content = std::fs::read_to_string(path.as_ref())?;
        let workflow: Self = toml::from_str(&content)?;
        if workflow.steps.is_empty() {
            bail!("workflow '{}' has no steps", workflow.name);
        }
        Ok(workflow)
    }
}

/// Result of one workflow step.
#[derive(Debug, Clone, Serialize)]
pub struct StepReport {
    pub module_id: String,
    pub status: ModuleStatus,
    pub findings: usize,
    pub errors: usize,
    pub duration_ms: u128,
}

/// Aggregated workflow result.
#[derive(Debug, Clone, Serialize)]
pub struct WorkflowReport {
    pub name: String,
    pub target: Option<String>,
    pub steps: Vec<StepReport>,
    pub findings: Vec<Value>,
    pub total_findings: usize,
    pub total_errors: usize,
}

impl WorkflowReport {
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("Workflow: {}\n", self.name));
        if let Some(t) = &self.target {
            out.push_str(&format!("Target: {}\n", t));
        }
        out.push_str(&format!(
            "Steps: {} · findings: {} · errors: {}\n\n",
            self.steps.len(),
            self.total_findings,
            self.total_errors
        ));
        for step in &self.steps {
            out.push_str(&format!(
                "[{:?}] {} — {} findings, {} errors ({} ms)\n",
                step.status, step.module_id, step.findings, step.errors, step.duration_ms
            ));
        }
        out
    }
}

/// Run a workflow.
///
/// Each step receives the shared target plus a `previous_findings` array in
/// its config so later modules can operate on earlier results.
pub fn run_workflow(
    workflow: &Workflow,
    modules_dir: &Path,
    target_override: Option<&str>,
    flag_regex_override: Option<&str>,
) -> Result<WorkflowReport> {
    let modules = discover_modules(modules_dir)?;
    let registry = imi_kernel::runner::default_registry();
    let target = target_override
        .or(workflow.target.as_deref())
        .map(|s| s.to_string());
    let flag_regex = flag_regex_override.or(workflow.flag_regex.as_deref());

    let mut step_reports = Vec::new();
    let mut all_findings: Vec<Value> = Vec::new();
    let mut total_errors = 0usize;

    for step in &workflow.steps {
        if !step.enabled {
            step_reports.push(StepReport {
                module_id: step.module.clone(),
                status: ModuleStatus::Skipped,
                findings: 0,
                errors: 0,
                duration_ms: 0,
            });
            continue;
        }

        let module = modules
            .iter()
            .find(|m| m.manifest.id == step.module)
            .with_context(|| format!("module '{}' not found", step.module))?;

        let mut config = step.config.clone();
        if config.is_null() {
            config = json!({});
        }
        if let Some(obj) = config.as_object_mut() {
            obj.insert("previous_findings".to_string(), json!(all_findings));
        }

        let input = ModuleInput {
            contract_version: CONTRACT_VERSION.to_string(),
            module_id: module.manifest.id.clone(),
            mode: Mode::Check,
            target: Target {
                os: "linux".to_string(),
                distro: None,
                version: None,
                role: None,
                profile: Some(workflow.name.clone()),
                value: target.clone(),
                flag_regex: flag_regex.map(|s| s.to_string()),
            },
            config,
            limits: Limits {
                timeout_ms: module.manifest.timeout_ms,
                max_output_bytes: 1_048_576,
            },
        };

        let options = imi_kernel::runner::RunOptions {
            timeout_ms: module.manifest.timeout_ms,
            max_output_bytes: 1_048_576,
            ..Default::default()
        };
        let exec = registry.execute(
            &module.manifest.runner,
            &module.manifest,
            &module.module_dir,
            &input,
            &options,
        );

        let mut findings = match exec.output {
            Some(out) => {
                let mut f = out.findings;
                redact_findings(&mut f);
                total_errors += out.errors.len();
                f
            }
            None => Vec::new(),
        };
        total_errors += exec.errors.len();

        let report_findings = findings.len();
        let report_errors = total_errors;
        for finding in &findings {
            if let Ok(value) = serde_json::to_value(finding) {
                all_findings.push(value);
            }
        }

        step_reports.push(StepReport {
            module_id: module.manifest.id.clone(),
            status: exec.status,
            findings: report_findings,
            errors: exec.errors.len(),
            duration_ms: exec.duration_ms,
        });
        let _ = &mut findings;
        let _ = report_errors;
    }

    let total_findings = all_findings.len();
    Ok(WorkflowReport {
        name: workflow.name.clone(),
        target,
        steps: step_reports,
        findings: all_findings,
        total_findings,
        total_errors,
    })
}

/// List workflow definitions in a directory.
pub fn list_workflows(dir: &Path) -> Result<Vec<(String, Workflow)>> {
    let mut result = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map(|e| e == "toml").unwrap_or(false) {
                if let Ok(workflow) = Workflow::load(&path) {
                    result.push((path.to_string_lossy().to_string(), workflow));
                }
            }
        }
    }
    result.sort_by(|a, b| a.1.name.cmp(&b.1.name));
    Ok(result)
}
