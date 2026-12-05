//! Contract and fault-injection tests — ported from grass-core/tests/basic.rs
//! and extended for imi-core's contract.

use imi_kernel::{
    discover_modules, run_scan, run_scan_with_progress, Profile, ScanEvent, ScanOptions,
};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn tmp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("imi-test-{name}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_manifest(dir: &PathBuf, id: &str, entrypoint: &str, timeout: u64) {
    fs::create_dir_all(dir.join("bin")).unwrap();
    let manifest = format!(
        r#"{{
  "contract_version":"1.0",
  "id":"{id}",
  "version":"0.1.0",
  "name":"Demo",
  "description":"demo module",
  "type":"audit",
  "entrypoint":"{entrypoint}",
  "supported_targets":[{{"os":"linux"}}],
  "timeout_ms":{timeout}
}}"#
    );
    fs::write(dir.join("manifest.json"), manifest).unwrap();
}

fn write_script(dir: &PathBuf, name: &str, body: &str) {
    let path = dir.join("bin").join(name);
    fs::write(&path, body).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).unwrap();
    }
}

fn write_profile(root: &PathBuf) -> PathBuf {
    let path = root.join("profile.toml");
    fs::write(
        &path,
        "profile='t'\ntarget_role='desktop'\ntarget_os='linux'\n",
    )
    .unwrap();
    path
}

#[test]
fn loads_profile() {
    let dir = tmp_dir("profile");
    let path = dir.join("desktop.toml");
    fs::write(
        &path,
        r#"
profile = "desktop-baseline"
target_role = "desktop"
target_os = "linux"

[modules.ssh-audit]
enabled = true
required = false
"#,
    )
    .unwrap();
    let p = Profile::load(&path).unwrap();
    assert_eq!(p.profile, "desktop-baseline");
    assert_eq!(p.target_role, "desktop");
    assert!(p.modules.get("ssh-audit").unwrap().enabled);
}

#[test]
fn discovers_module_manifest() {
    let dir = tmp_dir("modules");
    let mdir = dir.join("demo");
    write_manifest(&mdir, "demo", "./bin/demo.sh", 1000);
    let modules = discover_modules(&dir).unwrap();
    assert_eq!(modules.len(), 1);
    assert_eq!(modules[0].manifest.id, "demo");
}

#[test]
fn run_scan_with_fake_module() {
    let root = tmp_dir("scan");
    let modules_dir = root.join("modules");
    let mdir = modules_dir.join("demo");
    write_manifest(&mdir, "demo", "./bin/demo.sh", 5000);
    write_script(
        &mdir,
        "demo.sh",
        "#!/usr/bin/env bash\ncat >/dev/null || true\necho '{\"contract_version\":\"1.0\",\"module_id\":\"demo\",\"module_version\":\"0.1.0\",\"status\":\"ok\",\"findings\":[],\"errors\":[]}'\n",
    );
    let profile_path = write_profile(&root);
    let report = run_scan(ScanOptions {
        profile_path: &profile_path,
        modules_dir: &modules_dir,
        target: None,
        flag_regex: None,
        audit_log_path: None,
    })
    .unwrap();
    assert_eq!(report.summary.total_modules, 1);
    assert_eq!(report.summary.ok, 1);
    assert_eq!(report.summary.error, 0);
}

#[test]
fn run_scan_handles_invalid_json_output() {
    let root = tmp_dir("badjson");
    let modules_dir = root.join("modules");
    let mdir = modules_dir.join("demo");
    write_manifest(&mdir, "demo", "./bin/demo.sh", 5000);
    write_script(&mdir, "demo.sh", "#!/usr/bin/env bash\necho 'not json'\n");
    let profile_path = write_profile(&root);
    let report = run_scan(ScanOptions {
        profile_path: &profile_path,
        modules_dir: &modules_dir,
        target: None,
        flag_regex: None,
        audit_log_path: None,
    })
    .unwrap();
    assert_eq!(report.summary.error, 1);
    assert!(report.modules[0]
        .errors
        .iter()
        .any(|e| e.code == "OUTPUT_INVALID_JSON"));
}

#[test]
fn run_scan_handles_timeout() {
    let root = tmp_dir("timeout");
    let modules_dir = root.join("modules");
    let mdir = modules_dir.join("demo");
    write_manifest(&mdir, "demo", "./bin/demo.sh", 200);
    write_script(
        &mdir,
        "demo.sh",
        "#!/usr/bin/env bash\nsleep 5\necho '{}'\n",
    );
    let profile_path = write_profile(&root);
    let report = run_scan(ScanOptions {
        profile_path: &profile_path,
        modules_dir: &modules_dir,
        target: None,
        flag_regex: None,
        audit_log_path: None,
    })
    .unwrap();
    assert_eq!(report.summary.error, 1);
    assert!(report.modules[0].errors.iter().any(|e| e.code == "TIMEOUT"));
}

#[test]
fn run_scan_handles_nonzero_exit() {
    let root = tmp_dir("exit");
    let modules_dir = root.join("modules");
    let mdir = modules_dir.join("demo");
    write_manifest(&mdir, "demo", "./bin/demo.sh", 5000);
    write_script(
        &mdir,
        "demo.sh",
        "#!/usr/bin/env bash\necho '{\"contract_version\":\"1.0\",\"module_id\":\"demo\",\"module_version\":\"0.1.0\",\"status\":\"ok\",\"findings\":[],\"errors\":[]}'\nexit 2\n",
    );
    let profile_path = write_profile(&root);
    let report = run_scan(ScanOptions {
        profile_path: &profile_path,
        modules_dir: &modules_dir,
        target: None,
        flag_regex: None,
        audit_log_path: None,
    })
    .unwrap();
    assert_eq!(report.summary.error, 1);
    assert!(report.modules[0]
        .errors
        .iter()
        .any(|e| e.code == "EXIT_NONZERO"));
}

#[test]
fn discover_rejects_invalid_manifest_id() {
    let dir = tmp_dir("badmanifest");
    let mdir = dir.join("demo");
    fs::create_dir_all(&mdir).unwrap();
    fs::write(
        mdir.join("manifest.json"),
        r#"{
  "contract_version":"1.0","id":"Bad Id","version":"0.1.0","name":"Demo","description":"demo",
  "type":"audit","entrypoint":"./bin/demo.sh","supported_targets":[{"os":"linux"}],"timeout_ms":1000
}"#,
    )
    .unwrap();
    let err = discover_modules(&dir).unwrap_err().to_string();
    assert!(err.contains("MANIFEST_ID_INVALID"));
}

#[test]
fn run_scan_rejects_output_module_id_mismatch() {
    let root = tmp_dir("mismatch");
    let modules_dir = root.join("modules");
    let mdir = modules_dir.join("demo");
    write_manifest(&mdir, "demo", "./bin/demo.sh", 5000);
    write_script(
        &mdir,
        "demo.sh",
        "#!/usr/bin/env bash\necho '{\"contract_version\":\"1.0\",\"module_id\":\"other\",\"module_version\":\"0.1.0\",\"status\":\"ok\",\"findings\":[],\"errors\":[]}'\n",
    );
    let profile_path = write_profile(&root);
    let report = run_scan(ScanOptions {
        profile_path: &profile_path,
        modules_dir: &modules_dir,
        target: None,
        flag_regex: None,
        audit_log_path: None,
    })
    .unwrap();
    assert_eq!(report.summary.error, 1);
    assert!(report.modules[0]
        .errors
        .iter()
        .any(|e| e.code == "OUTPUT_MODULE_ID_MISMATCH"));
}

#[test]
fn stream_events_are_captured() {
    let root = tmp_dir("stream");
    let modules_dir = root.join("modules");
    let mdir = modules_dir.join("demo");
    write_manifest(&mdir, "demo", "./bin/demo.sh", 5000);
    write_script(
        &mdir,
        "demo.sh",
        r#"#!/usr/bin/env bash
cat >/dev/null
echo '{"type":"progress","percent":50,"msg":"halfway"}'
echo '{"contract_version":"1.0","module_id":"demo","module_version":"0.1.0","status":"ok","findings":[],"errors":[]}'
"#,
    );
    let input = imi_module_api::build_input(
        "demo",
        imi_module_api::Target {
            os: "linux".into(),
            distro: None,
            version: None,
            role: None,
            profile: None,
            value: None,
            flag_regex: None,
        },
        serde_json::json!({}),
    );
    let options = imi_kernel::runner::RunOptions {
        timeout_ms: 5_000,
        ..Default::default()
    };
    let exec = imi_kernel::runner::run_module(
        &discover_modules(&modules_dir).unwrap()[0].manifest,
        &mdir,
        &input,
        &options,
    );
    assert_eq!(exec.stream_events.len(), 1);
    assert!(exec.output.is_some());
}

#[test]
fn progress_events_are_emitted() {
    let root = tmp_dir("events");
    let modules_dir = root.join("modules");
    let mdir = modules_dir.join("demo");
    write_manifest(&mdir, "demo", "./bin/demo.sh", 5000);
    write_script(
        &mdir,
        "demo.sh",
        "#!/usr/bin/env bash\ncat >/dev/null\necho '{\"contract_version\":\"1.0\",\"module_id\":\"demo\",\"module_version\":\"0.1.0\",\"status\":\"ok\",\"findings\":[],\"errors\":[]}'\n",
    );
    let profile_path = write_profile(&root);
    let mut events = Vec::new();
    run_scan_with_progress(
        ScanOptions {
            profile_path: &profile_path,
            modules_dir: &modules_dir,
            target: None,
            flag_regex: None,
            audit_log_path: None,
        },
        |event| events.push(event),
    )
    .unwrap();
    assert!(events
        .iter()
        .any(|e| matches!(e, ScanEvent::ScanStarted { .. })));
    assert!(events
        .iter()
        .any(|e| matches!(e, ScanEvent::ScanFinished { .. })));
}

#[test]
fn runner_registry_has_builtin_adapters() {
    let registry = imi_kernel::runner::default_registry();
    assert!(registry.has("native"));
    assert!(registry.has("container"));
    assert!(registry.has("nix"));
    assert!(registry.names().contains(&"native".to_string()));
}

#[test]
fn unknown_runner_falls_back_to_native() {
    let root = tmp_dir("fallback");
    let modules_dir = root.join("modules");
    let mdir = modules_dir.join("demo");
    write_manifest(&mdir, "demo", "./bin/demo.sh", 5000);
    write_script(
        &mdir,
        "demo.sh",
        "#!/usr/bin/env bash\ncat >/dev/null\necho '{\"contract_version\":\"1.0\",\"module_id\":\"demo\",\"module_version\":\"0.1.0\",\"status\":\"ok\",\"findings\":[],\"errors\":[]}'\n",
    );
    let module = &discover_modules(&modules_dir).unwrap()[0];
    let input = imi_module_api::build_input(
        "demo",
        imi_module_api::Target {
            os: "linux".into(),
            distro: None,
            version: None,
            role: None,
            profile: None,
            value: None,
            flag_regex: None,
        },
        serde_json::json!({}),
    );
    let registry = imi_kernel::runner::default_registry();
    let exec = registry.execute(
        "does-not-exist",
        &module.manifest,
        &module.module_dir,
        &input,
        &imi_kernel::runner::RunOptions::default(),
    );
    assert!(exec.output.is_some());
    assert!(exec.errors.iter().any(|e| e.code == "RUNNER_FALLBACK"));
}

#[test]
fn real_audit_modules_are_discovered_and_valid() {
    // Use the repository's modules directory if running from repo root.
    let repo_modules = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modules");
    if !repo_modules.exists() {
        return;
    }
    let modules = discover_modules(&repo_modules).unwrap();
    assert!(
        modules.len() >= 8,
        "expected at least 8 modules, got {}",
        modules.len()
    );
    for m in &modules {
        assert!(imi_kernel::validate::validate_manifest(&m.manifest).is_empty());
        assert!(m.module_dir.join(&m.manifest.entrypoint).exists());
    }
}
