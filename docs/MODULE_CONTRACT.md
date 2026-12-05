# Module Contract — imi-core v1.0

## 1. Execution model

- A module is a separate process.
- The kernel writes **one** JSON `ModuleInput` to the module's stdin.
- The module writes **exactly one** JSON `ModuleOutput` to stdout.
- `stderr` is for diagnostics only, never for results.
- Non-zero exit means execution error.
- The kernel enforces timeout, output limits, and schema validation.
- Optional: the module may emit JSONL `StreamEvent` lines before the final
  `ModuleOutput` for real-time log/progress/finding feedback.

## 2. Module layout

```
modules/<category>/<module-id>/
  manifest.json
  bin/<executable>
  main.go / Cargo.toml / src/ ...   (source, optional)
  README.md                         (human docs, not source of truth)
```

## 3. Manifest (`manifest.json`)

```json
{
  "contract_version": "1.0",
  "id": "ssh-audit",
  "version": "0.1.0",
  "name": "SSH Audit",
  "description": "Checks SSH daemon configuration",
  "type": "audit",
  "entrypoint": "./bin/ssh-audit",
  "category": "audit",
  "language": "python",
  "supported_targets": [{"os": "linux", "roles": ["desktop", "server"]}],
  "privileges": {"required": false, "mode": "unprivileged"},
  "timeout_ms": 30000,
  "tags": ["ssh", "hardening", "audit"],
  "build_cmd": "go build -o bin/scan main.go",
  "doctor_cmd": null,
  "installer_cmd": null,
  "runner": "native"
}
```

### Required fields

| Field | Type | Rule |
|-------|------|------|
| `contract_version` | string | must be `"1.0"` |
| `id` | string | `[a-z0-9-]+` |
| `version` | string | non-empty (SemVer recommended) |
| `name` | string | non-empty |
| `description` | string | non-empty |
| `type` | string | `audit`, `triage`, `recon`, `forensic`, `web`, `ctf`, `utility` |
| `entrypoint` | string | non-empty, no `..`, inside module dir |

Optional fields default: `category`, `language` (`any`), `supported_targets`,
`privileges`, `timeout_ms` (30000), `tags`, `build_cmd`, `doctor_cmd`,
`installer_cmd`, `runner` (`native`), `args`.

## 4. Input

```json
{
  "contract_version": "1.0",
  "module_id": "ssh-audit",
  "mode": "check",
  "target": {
    "os": "linux",
    "distro": "ubuntu",
    "version": "24.04",
    "role": "server",
    "profile": "server-baseline",
    "value": "https://example.com",
    "flag_regex": "ctf{.*}"
  },
  "config": {"sshd_config_path": "/etc/ssh/sshd_config"},
  "limits": {"timeout_ms": 30000, "max_output_bytes": 1048576}
}
```

`mode` is `check` in v1.0. `dry_run` and `apply` are reserved for future
versions. `config` comes from the profile's `[modules.<id>.config]` section.

## 5. Output

```json
{
  "contract_version": "1.0",
  "module_id": "ssh-audit",
  "module_version": "0.1.0",
  "status": "warning",
  "started_at": null,
  "finished_at": null,
  "findings": [
    {
      "id": "SSH-001",
      "severity": "high",
      "title": "Root login is permitted",
      "description": "SSHD permits root login.",
      "evidence": {"path": "/etc/ssh/sshd_config", "observed": "PermitRootLogin yes"},
      "expected": "PermitRootLogin no",
      "actual": "PermitRootLogin yes",
      "recommendation": "Disable root login.",
      "remediation": {"supported": false, "kind": "none"},
      "references": [],
      "tags": ["ssh"]
    }
  ],
  "errors": []
}
```

### Status

`ok` | `warning` | `error` | `skipped`

### Severity

`info` | `low` | `medium` | `high` | `critical`

### Finding rules

- `id`, `severity`, `title` are required.
- For audit findings, `evidence` and `recommendation` are expected; for
  triage/CTF findings they are optional but `id` and `title` remain required.
- `evidence` must never contain secrets (passwords, hashes, private keys).

### Error object

```json
{"code": "CONFIG_NOT_FOUND", "message": "sshd_config missing", "path": "/etc/ssh/sshd_config", "recoverable": true}
```

## 6. Stream events (optional)

Lines before the final output may be:

```json
{"type": "log", "level": "info", "msg": "Starting scan"}
{"type": "progress", "percent": 45, "msg": "Checked 20/45 paths"}
{"type": "finding", "finding": { "...": "..." }}
```

The kernel validates the final `ModuleOutput`; stream events are advisory.

## 7. Kernel error codes

`MANIFEST_INVALID`, `UNSUPPORTED_TARGET`, `INPUT_INVALID`, `SPAWN_FAILED`,
`ENTRYPOINT_ESCAPE`, `TIMEOUT`, `OUTPUT_LIMIT`, `OUTPUT_INVALID_JSON`,
`EXIT_NONZERO`, `STDERR`, `OUTPUT_MODULE_ID_MISMATCH`.

## 8. Security rules

- No shell interpolation; direct exec only.
- Entrypoints cannot escape the module directory.
- Paths and arguments are validated.
- Secrets must not appear in stdout/stderr/reports.
- stdout/stderr are size-limited.
- Modules are idempotent in `check` mode.
- Manifest is the only source of truth about privileges.

## 9. Versioning

`contract_version` is required in manifest, input, and output. The kernel
supports only `1.0`; incompatible versions are rejected. Additive fields may
appear in minor versions; breaking changes require a new major version.
