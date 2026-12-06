# Threat Model — imi-core

## 1. Assets

| Asset | Why it matters |
|-------|----------------|
| Host integrity | The platform must not weaken the system |
| Data confidentiality | `/etc/shadow`, keys, tokens must not leak |
| Report integrity | Findings must reflect reality |
| Kernel/module integrity | Manifest substitution means arbitrary code execution |
| Scan availability | One module must not block the whole run |
| Audit trail | Actions must be traceable |

## 2. Trust boundaries

```
[Operator] → [imi-cli] → [profiles/manifests on disk]
                           |
[imi-kernel/runner] === trust boundary === [module process]
        |                                      |
        +→ filesystem / system commands         |
        +→ reports / audit log                  |
```

CLI arguments, profiles, manifests, module stdout/stderr, and system data are
untrusted until validated. Modules are semi-trusted at best, even local ones.

## 3. Threats and mitigations

| ID | Threat | Mitigation |
|----|--------|------------|
| T1 | Malicious module executes arbitrary actions | Allowlist-style discovery, declared privileges, manifest review |
| T2 | Command injection via config/input | Direct exec, no shell, typed contract |
| T3 | Path traversal | Entrypoint/hook validation, no `..`, entrypoint confined to module dir |
| T4 | Secret leakage in findings/logs | `evidence` rules, tests, redaction policy |
| T5 | DoS by hung/noisy module | Timeout, stdout/stderr limit, kill process, fail-isolated |
| T6 | Manifest/module substitution on disk | Directory permissions, controlled source |
| T7 | Malformed output crashes kernel | Strict JSON parse, schema validation, size limits |
| T8 | False findings / false confidence | Required evidence + recommendation for audit findings, fixture tests |
| T9 | Dangerous remediation | `check`-only in v1.0; remediation fields reserved, not executed |
| T10 | TOCTOU on future changes | Audit-only; evidence records observed state |
| T11 | Privilege escalation via kernel | Unprivileged core, no setuid, declared module privileges |
| T12 | Audit log tampering | Separate append-only file with restricted permissions |

## 4. Untrusted inputs

CLI arguments, profiles/config, manifests, module stdout/stderr, system files
read by modules, module names/paths, and external paths in config.

All are validated before use in critical operations.

## 5. Privilege policy

- Core never requires root.
- Modules are `unprivileged` by default.
- Elevated modules declare `privileges.required = true` and explain why.
- Audit log records whether a privileged module was executed.
- Any future `apply` mode requires an explicit flag and confirmed profile.

## 6. Implementation requirements

- [x] Direct process spawn, no `sh -c`
- [x] Manifest/input/output validation with error codes
- [x] Secret-redaction filters on all findings and error messages (T4)
- [x] Optional entrypoint SHA-256 verification before execution (T6)
- [x] Explicit `authorize = true` gate for network discovery modules
- [x] Per-module timeout
- [x] stdout/stderr size limits
- [x] Path validation and entrypoint containment
- [x] Audit log for every module execution
- [x] A module error does not stop the scan
- [x] Profiles constrain applicability
- [x] Contract/fault-injection tests

## 7. Residual risks

- A local user who can modify the modules directory can substitute a module.
- Without module signatures, trust is limited to source control and permissions.
- Audit-only does not fix the issues it reports.
- Checks outside Ubuntu LTS are best-effort.
