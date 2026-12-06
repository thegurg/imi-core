//! Sandbox profile generation (M5: seccomp / AppArmor).
//!
//! Generates machine-checkable profiles from a module's declared privileges.
//! The kernel does not apply them — operators review and load the profiles.

use imi_module_api::Manifest;
use serde_json::{json, Value};

/// Syscalls denied by the generated Docker seccomp profile. These are
/// high-risk capabilities not needed by ordinary audit modules.
pub const DENIED_SYSCALLS: &[&str] = &[
    "bpf",
    "keyctl",
    "add_key",
    "request_key",
    "ptrace",
    "process_vm_readv",
    "process_vm_writev",
    "mount",
    "umount",
    "umount2",
    "pivot_root",
    "chroot",
    "setns",
    "reboot",
    "swapon",
    "swapoff",
    "init_module",
    "delete_module",
    "finit_module",
    "acct",
    "quotactl",
    "syslog",
    "personality",
    "iopl",
    "ioperm",
    "vm86",
    "vm86old",
    "modify_ldt",
    "pciconfig_read",
    "pciconfig_write",
];

/// Generate an AppArmor profile for a module from its declared privileges.
pub fn apparmor_profile(manifest: &Manifest) -> String {
    let name = format!("imi-{}", manifest.id);
    let mut out = String::new();
    out.push_str(&format!(
        "profile {} flags=(attach_disconnected, complain) {{\n",
        name
    ));
    // Self-contained: no system includes, so the profile parses on any distro
    // regardless of its tunables/abstractions package state.
    if manifest.privileges.required {
        out.push_str("  # Privileged module — review manually before enforcing.\n");
    }
    if manifest.privileges.paths_read.is_empty() {
        out.push_str("  deny network,\n");
    } else {
        out.push_str("  network inet stream,\n  network inet dgram,\n");
    }

    out.push_str("  / r,\n");
    let entrypoint = manifest.entrypoint.trim_start_matches("./");
    out.push_str(&format!("  /**/{entrypoint} rix,\n"));

    if manifest.privileges.paths_read.is_empty() {
        out.push_str("  /** r,\n");
    } else {
        for path in &manifest.privileges.paths_read {
            out.push_str(&format!("  {path} r,\n"));
        }
    }
    for path in &manifest.privileges.paths_write {
        out.push_str(&format!("  {path} rw,\n"));
    }
    out.push_str("}\n");
    out
}

/// Generate a Docker-compatible seccomp JSON profile.
pub fn seccomp_profile(manifest: &Manifest) -> String {
    let mut denied: Vec<Value> = DENIED_SYSCALLS
        .iter()
        .map(|name| {
            json!({
                "name": name,
                "action": "SCMP_ACT_ERRNO",
                "args": []
            })
        })
        .collect();

    // Modules without declared network paths get all socket syscalls denied.
    if manifest.privileges.paths_read.is_empty() {
        for name in [
            "socket", "connect", "bind", "listen", "accept", "sendto", "recvfrom",
        ] {
            denied.push(json!({ "name": name, "action": "SCMP_ACT_ERRNO", "args": [] }));
        }
    }

    let profile = json!({
        "defaultAction": "SCMP_ACT_ALLOW",
        "architectures": ["SCMP_ARCH_X86_64", "SCMP_ARCH_AARCH64"],
        "syscalls": denied
    });
    serde_json::to_string_pretty(&profile).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_manifest() -> Manifest {
        Manifest {
            contract_version: "1.0".into(),
            id: "sample".into(),
            version: "0.1.0".into(),
            name: "Sample".into(),
            description: "sample".into(),
            module_type: imi_module_api::ModuleType::Audit,
            entrypoint: "./bin/sample".into(),
            category: None,
            language: "python".into(),
            supported_targets: vec![],
            privileges: imi_module_api::Privileges {
                required: false,
                mode: "unprivileged".into(),
                capabilities: vec![],
                paths_read: vec!["/etc/passwd".into()],
                paths_write: vec![],
                commands: vec![],
            },
            timeout_ms: 30_000,
            tags: vec![],
            build_cmd: None,
            doctor_cmd: None,
            installer_cmd: None,
            runner: "native".into(),
            entrypoint_sha256: None,
            args: vec![],
        }
    }

    #[test]
    fn apparmor_contains_declared_paths() {
        let profile = apparmor_profile(&sample_manifest());
        assert!(profile.contains("profile imi-sample"));
        assert!(profile.contains("network inet stream,"));
        assert!(profile.contains("/etc/passwd r,"));
        assert!(profile.contains("/**/bin/sample rix,"));
    }

    #[test]
    fn seccomp_denies_high_risk_syscalls() {
        let profile = seccomp_profile(&sample_manifest());
        assert!(profile.contains("SCMP_ACT_ALLOW"));
        assert!(profile.contains("\"bpf\""));
        assert!(profile.contains("\"ptrace\""));
    }
}
