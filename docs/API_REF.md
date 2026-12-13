# API Reference — imi-core

## Crates

### `imi-module-api`

Versioned contract types.

| Type | Purpose |
|------|---------|
| `CONTRACT_VERSION` | `"1.0"` |
| `Manifest` | Module metadata from `manifest.json` |
| `ModuleInput` | Kernel → module payload |
| `ModuleOutput` | Module → kernel result |
| `StreamEvent` | Optional JSONL events (`log`, `progress`, `finding`) |
| `Finding` | Normalized finding |
| `Severity` | `info` … `critical` |
| `ModuleStatus` | `ok`, `warning`, `error`, `skipped` |
| `Mode` | `check` (v1.0), `dry_run`/`apply` reserved |
| `Target` | OS/role/target value/flag regex |
| `Limits` | timeout + output bytes |
| `Privileges` | Declared module privileges |
| `SupportedTarget` | OS/distro/versions/roles |
| `Evidence`, `Remediation`, `ModuleError` | Finding details |

Helpers: `build_input(module_id, target, config)`, `build_output(...)`.

### `imi-kernel`

| Function / type | Purpose |
|-----------------|---------|
| `discover_modules(dir)` | Find and validate all modules |
| `find_module(dir, id)` | Find one module by id |
| `validate_manifest(&Manifest)` | Returns `Vec<ValidationError>` |
| `validate_output(&ModuleOutput, id)` | Validates final output |
| `run_module(&Manifest, &ModuleDir, &ModuleInput, &RunOptions)` | Execute one module |
| `RunOptions { timeout_ms, max_output_bytes, extra_args, image, nix_shell, memory_mb, cpus }` | Run configuration |
| `RunnerAdapter` (trait) | Pluggable runner interface |
| `NativeRunner` | Direct-exec adapter |
| `ContainerRunner` | Docker/Podman adapter (mounts module dir at `/module`) |
| `NixRunner` | `nix develop` adapter |
| `RunnerRegistry` / `default_registry()` | Adapter registry with native/container/nix |
| `redact_text`, `redact_findings` | Secret-redaction filters (T4) |
| `templating::expand` | Fuzztag-lite target expansion |
| `imi_workflow::Workflow`, `run_workflow` | Sequential module orchestration |
| `sandbox::apparmor_profile`, `sandbox::seccomp_profile` | Generate sandbox profiles from manifest privileges |
| `verify_module`, `sha256_file` | Optional entrypoint SHA-256 verification (T6) |
| `RegistryIndex`, `resolve_path`, `is_registry_id` | Module catalog / `plugin install <id>` |
| `run_scan(ScanOptions)` | Full profile scan |
| `run_scan_with_progress(opts, callback)` | Scan with `ScanEvent` callbacks |
| `run_scan_with_progress_cancellable(opts, callback, should_cancel)` | Cancellable scan |
| `ScanEvent` | `scan_started`, `module_started`, `module_finished`, `scan_finished` |
| `Profile::load(path)` | Load TOML profile |
| `ScanReport` / `ModuleReport` / `Summary` | Report model |
| `Config::load()` / `load_config()` | Global config |
| `init()` | Create `~/.imi` directories |

### `imi-doctor`

| Type / function | Purpose |
|-----------------|---------|
| `DoctorResult::check(&Path)` | Full health check on a module dir |
| `DoctorResult::by_id(&Path, id)` | Health check by module id |
| `DoctorResult::print_report()` | Human-readable output |
| `DoctorCheck` | Individual check result |

### `imi-installer`

| Function | Purpose |
|----------|---------|
| `install(modules_dir, source)` | Install from Git or local path, run hooks |
| `remove(modules_dir, id)` | Remove an installed module |
| `new_module(modules_dir, category, id, lang)` | Generate a skeleton |

### `imi-web`

Axum REST API:

| Endpoint | Response |
|----------|----------|
| `GET /` | Static single-page UI (HTML) |
| `GET /app.js`, `/style.css` | Frontend assets |
| `GET /api/health` | Health status |
| `GET /api/paths` | Resolved modules/profiles/reports/registry paths |
| `GET /ws/scan` | WebSocket stream of `ScanEvent`s |
| `GET /api/modules` | Discovered modules |
| `GET /api/profiles` | Profiles with description, role and module list |
| `GET /api/profiles/:name` | Detail for one profile |
| `POST /api/scan` | Start scan (`{profile, target?, flag_regex?}`) → job id |
| `POST /api/scan/cancel` | Request cancellation of the running scan |
| `GET /api/scan/status` | Live job status + progress |
| `GET /api/reports` | Saved report ids |
| `GET /api/reports/:id` | Full `ScanReport` JSON |
| `POST /api/doctor/:id` | Doctor check text |

Run with `imi-web --modules-dir modules --bind 127.0.0.1:8080`.

### `imi-tui`

Terminal UI (ratatui) with three views:

- **Modules** — module browser + manifest detail + doctor output
- **Report** — findings list with severity and full detail pane
- **Config** — profile selector (`←/→`), target editor (`t`), scan trigger (`s`)

Keys: `Tab` switch view · `j/k` move · `Enter` doctor (Modules) · `s` scan ·
`r` refresh · `q` quit.

Run with `imi-tui --modules-dir modules --profiles-dir profiles`.

## CLI reference

See `imi-core --help` and the [README](../README.md). The CLI also includes
`imi-core run <id> --target T [--image IMG] [--memory MB] [--cpus N] [--runner NAME]`
to run a module with adapter overrides (`native`, `container`, `nix`, `bubblewrap`).
`imi-core workflow list|run` orchestrates sequential module chains.
`imi-core sandbox profile <id>` and `imi-core sandbox seccomp <id>` print
generated AppArmor / Docker seccomp profiles from the module's declared privileges.
`imi-core sandbox enforce <id> [--install]` stages or installs an AppArmor profile.
`imi-core report <file.json> [--format text|json] [--compliance]` to re-render
saved reports with optional CIS control annotations. `imi-core plugin install <id>
--registry-dir <dir>` resolves registry ids from `modules/index.toml`.
Exit codes:

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | High/critical findings (or `--fail-on-findings`) |
| 2 | Execution/contract error |

## Error codes

Manifest: `MANIFEST_CONTRACT_VERSION`, `MANIFEST_ID_EMPTY`,
`MANIFEST_ID_INVALID`, `MANIFEST_VERSION_EMPTY`, `MANIFEST_NAME_EMPTY`,
`MANIFEST_DESCRIPTION_EMPTY`, `MANIFEST_ENTRYPOINT_EMPTY`,
`MANIFEST_ENTRYPOINT_TRAVERSAL`, `MANIFEST_TIMEOUT_INVALID`,
`MANIFEST_RUNNER_EMPTY`.

Output: `OUTPUT_CONTRACT_VERSION`, `OUTPUT_MODULE_ID_MISMATCH`,
`OUTPUT_INVALID_JSON`, `FINDING_ID_EMPTY`, `FINDING_TITLE_EMPTY`,
`FINDING_NO_CONTEXT`.

Execution: `SPAWN_FAILED`, `ENTRYPOINT_ESCAPE`, `INPUT_SERIALIZE_FAILED`,
`STDIN_WRITE_FAILED`, `TIMEOUT`, `OUTPUT_LIMIT`, `STDERR`, `EXIT_NONZERO`,
`WAIT_FAILED`.

## Reproducibility

The same profile and target produce the same findings and summary. Timestamps
and `scan_id` vary between runs.
