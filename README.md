# imi-core

**Modular Cybersecurity Kernel** — a unified, extensible platform for running
independent security modules written in any language.

imi-core combines the best of two earlier projects:
- the **contract-driven, validated, time-limited kernel** of `grass`
- the **multi-language, doctor/installer, flexible ecosystem** of `imi-core`

One kernel. Any language. Any tool. Safe execution.

---

## Features

- **Versioned module contract** (`ModuleInput` / `ModuleOutput`, v1.0)
- **Out-of-process isolation** — a failing module never kills the kernel
- **Strict validation** — manifest and output validated with stable error codes
- **Timeouts and output limits** — no hung or noisy module can block a scan
- **Multi-language modules** — Rust, Go, Python, shell, or any executable
- **Streaming events** — optional JSONL log/progress/finding events for long tasks
- **Profiles** — desktop/server baselines select and configure modules
- **Reports** — normalized findings, text/JSON output, JSONL audit log
- **Doctor and installer** — health checks, build hooks, install/remove/new
- **Runner adapters** — native, container (Docker/Podman), and Nix adapters
- **External tool bridges** — nvox, gethisengine, findarat, exiftool, binwalk
- **Security hardening** — secret redaction, optional module SHA-256 verification,
  web UI bearer token, explicit authorization gate for network discovery
- **Module registry** — `plugin install <id>` resolves ids from `modules/index.toml`
- **Compliance** — CIS control mapping via `report --compliance`
- **Two interfaces** — Web UI (axum REST API + Store tab) and TUI (ratatui)
- **Workflows** — sequential module chains with shared findings
- **Fuzztag-lite** — `{{int(1-10)}}`, `{{file(...)}}`, `{{env:VAR}}` target templates
- **Live progress** — WebSocket event stream in the web UI
- **Analytics pack** — dependency-free URL classification and log anomaly detection

---

## Quick Start

```bash
# Build everything
make release

# Initialize directories (~/.imi)
./target/release/imi-core init

# List discovered modules
./target/release/imi-core modules list --modules-dir modules

# Run a full scan
./target/release/imi-core scan \
  --profile profiles/desktop-baseline.toml \
  --modules-dir modules

# Check module health
./target/release/imi-core doctor ssh-audit --modules-dir modules

# Run one module with a target
./target/release/imi-core run web-recon \
  --target https://example.com --modules-dir modules

# Forensic/reconnaissance profile (external tools)
./target/release/imi-core scan --profile profiles/forensic-baseline.toml \
  --modules-dir modules --target ./evidence.png

# Start the web UI or terminal UI
make web   # http://127.0.0.1:8080 — dashboard, modules, scan, reports
make tui   # interactive: Tab views, j/k, Enter doctor, s scan, q quit
```

The web UI serves a full single-page app: live scan progress, a findings
report viewer with severity colors, module doctor checks, and profile/target
selection. The TUI has three views — Modules (browser + doctor), Report
(findings + detail), and Config (profile + target editing).

---

## Architecture

```
imi-core/
├── crates/
│   ├── imi-module-api/   # versioned contract types + schemas
│   ├── imi-kernel/       # registry, validator, runner, profiles, report, audit
│   ├── imi-cli/          # imi-core CLI
│   ├── imi-doctor/       # module health checks
│   ├── imi-installer/    # install / remove / new module
│   ├── imi-web/          # web UI + REST API
│   ├── imi-tui/          # terminal UI (ratatui)
│   └── imi-workflow/     # sequential module orchestration
├── modules/
│   ├── audit/            # 5 defensive security audit modules
│   ├── triage/           # python-audit, go-scan
│   ├── web/              # web-recon (Rust)
│   ├── forensic/         # nvox, gethisengine, exiftool, binwalk bridges
│   ├── recon/            # findarat bridge (authorization-gated)
│   ├── ctf/              # decoder-chain, rsa-check
│   ├── analytics/        # url-classifier, log-anomaly
│   └── utility/          # seeds service check
├── workflows/            # triage-pipeline.toml, audit-pipeline.toml
├── compliance/           # CIS control mapping
├── modules/index.toml    # 16-module registry catalog
├── profiles/             # desktop, server, forensic baselines
├── docs/                 # architecture, contract, dev guide, threat model
├── tests/                # contract + fault-injection tests
├── LICENSE               # MIT
└── Makefile
```

### Contract at a glance

The kernel writes one JSON object to module stdin:

```json
{
  "contract_version": "1.0",
  "module_id": "ssh-audit",
  "mode": "check",
  "target": { "os": "linux", "role": "server", "value": "..." },
  "config": {},
  "limits": { "timeout_ms": 30000, "max_output_bytes": 1048576 }
}
```

The module writes exactly one JSON object to stdout:

```json
{
  "contract_version": "1.0",
  "module_id": "ssh-audit",
  "module_version": "0.1.0",
  "status": "warning",
  "findings": [
    {
      "id": "SSH-001",
      "severity": "high",
      "title": "Root login is permitted",
      "evidence": { "path": "/etc/ssh/sshd_config", "observed": "PermitRootLogin yes" },
      "expected": "PermitRootLogin no",
      "recommendation": "Disable root login."
    }
  ],
  "errors": []
}
```

Optional JSONL stream events (`log`, `progress`, `finding`) may precede the
final output for real-time feedback.

---

## CLI Commands

| Command | Description |
|---------|-------------|
| `imi-core init` | Create default directories |
| `imi-core modules list [--kind TYPE]` | List discovered modules |
| `imi-core scan --profile P [--target T] [--format text\|json]` | Run a profile scan |
| `imi-core run MODULE --target T` | Run a single module directly |
| `imi-core doctor MODULE` | Health-check a module |
| `imi-core workflow list` / `run <name>` | List / run sequential module workflows |
| `imi-core report report.json [--compliance]` | Re-render a report, optionally with CIS controls |
| `imi-core plugin install SOURCE` | Install from Git URL, local path, or registry id (`--registry-dir`) |
| `imi-core plugin remove MODULE` | Remove a module |
| `imi-core plugin new CAT ID --lang LANG` | Generate a module skeleton |

---

## Documentation

| Document | Contents |
|----------|----------|
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Components, execution flow, ADRs |
| [`docs/MODULE_CONTRACT.md`](docs/MODULE_CONTRACT.md) | Full contract specification |
| [`docs/PLUGIN_DEV.md`](docs/PLUGIN_DEV.md) | Module development guide |
| [`docs/API_REF.md`](docs/API_REF.md) | Rust API reference |
| [`docs/CONFIG.md`](docs/CONFIG.md) | Configuration and profiles |
| [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md) | Threat model and mitigations |
| [`docs/TEST_PLAN.md`](docs/TEST_PLAN.md) | Testing strategy |
| [`docs/MODULES.md`](docs/MODULES.md) | Module catalog + separate-repo plan |
| [`docs/CONTRIBUTING.md`](docs/CONTRIBUTING.md) | Contribution guidelines |
| [`docs/CODE_OF_CONDUCT.md`](docs/CODE_OF_CONDUCT.md) | Community standards |
| [`MILESTONES.md`](MILESTONES.md) | Roadmap / TODO |

---

## Testing

```bash
make test        # 14 tests: contract, fault injection, streaming, discovery
```

---

## License

MIT — see [LICENSE](LICENSE).

imi-core builds on engineering concepts from the `grass` project (same author).
Those concepts — versioned contract, strict validation, timeouts/limits,
profiles, reports, audit log — are implemented here from scratch.

First-party modules are catalogued in [`modules/index.toml`](modules/index.toml)
and mirrored in the dedicated [`imi-modules`](../imi-modules) repository.
