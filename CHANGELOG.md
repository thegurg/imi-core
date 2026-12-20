# Changelog

All notable changes to imi-core are documented here. Format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- WebSocket `/ws/scan` live progress events in the web UI
- Analytics pack: `url-classifier`, `log-anomaly` (new `analytics` module type)
- Web UI Store tab: browser-based install/remove from the module registry
- `imi-core workflow list|run` with sequential module chains and shared findings
- Fuzztag-lite templates in scan targets (`{{int}}`, `{{list}}`, `{{file}}`, `{{env}}`)
- Two shipped workflows: `triage-pipeline`, `audit-pipeline`

### Added
- Guided Scan page (profile cards, target/flag help, module preview, live event log, inline results)
- Stop button with cancellable scans (`run_scan_with_progress_cancellable` in kernel)
- Rich `/api/profiles` data and `/api/profiles/:name`; `/api/scan/cancel`

### Fixed
- `libc-identify`: `known-libcs.json` used invalid `0x` hex literals in JSON,
  causing a `DATABASE_UNAVAILABLE` warning on every run; offsets are now
  decimal integers and a doctor script validates the database
- `rsa-check`: crashed on decimal numbers with leading zeros (e.g. `01`)
  due to `int(x, 0)`; numbers are now parsed base-10/base-16 explicitly
- `rsa-check`: skips binary files and ignores tiny numbers, eliminating
  false-critical "common factor" findings on binaries (verified on live server)
- `rop-gadget`: `config.base` now accepts integer, decimal or `0x` hex values
- Web UI Store no longer appears empty when `imi-web` is launched with no flags:
  modules/profiles/reports are bundled next to the binary by `build.rs` and
  resolved relative to the executable, independent of the working directory
- `/api/store` now reports a clear error instead of silently returning an empty list
- Store tab shows the resolved module/registry paths
- Audit: clippy warnings resolved across all crates
- Audit: `container-demo` disabled in baseline profiles (was timing out pulling an image)
- Audit: AppArmor profiles are now self-contained and use valid `deny network,` syntax;
  verified with `apparmor_parser -Q` on Arch

### Added
- `sandbox enforce <id>` with optional `--install` (root + apparmor_parser)
- Automatic seccomp application for container runs (`--apply-seccomp`)
- `rop-gadget` and `libc-identify` exploit-development modules
- Bubblewrap runner adapter (network/PID/IPC/UTS namespace isolation)
- `sandbox profile <id>` / `sandbox seccomp <id>` generators from declared privileges
- `--runner` override for `imi-core run`
- `pwn-checksec` and `rev-triage` modules
- Container adapter auto-detects podman/docker; verified end-to-end with Docker + alpine
- `--image`, `--memory`, `--cpus` overrides for `imi-core run`
- Nix adapter verified end-to-end on NixOS host via SSH
- Registry-id installs: `plugin install <id> --registry-dir <dir>`
- Secret redaction (T4), optional entrypoint SHA-256 verification (T6)
- Web UI bearer-token auth (`--token`) and report persistence across restarts
- Golden report fixture and contract fuzzing tests
- Container CPU/memory limits (`--memory`, `--cpus`)
- CTF `rsa-check`; forensic bridges for exiftool and binwalk
- Explicit `authorize = true` gate for network discovery
- CIS control mapping via `report --compliance`
- Full static Web UI (dashboard, modules, scan trigger, live progress, report viewer, doctor)
  with REST API: `/api/profiles`, `/api/scan`, `/api/scan/status`, `/api/reports`, `/api/reports/:id`, `/api/doctor/:id`
- TUI upgraded with Report viewer, Config view, and module detail/doctor pane
- `modules/index.toml` module catalog + `docs/MODULES.md` with separate-repo migration plan
- `MILESTONES.md` roadmap
- `report` CLI command to re-render saved JSON reports as text/JSON
- CTF module pack: `decoder-chain` (Base64/Base32/hex/URL/ROT13/reverse/XOR)
- Utility module pack: `seeds` read-only service availability check
- GitHub Actions CI workflow (format, check, test, build, contract verification)

## [0.2.0] - 2026-12-05

### Added
- Workspace architecture: `imi-module-api`, `imi-kernel`, `imi-cli`,
  `imi-doctor`, `imi-installer`, `imi-web`, `imi-tui`
- Versioned module contract (`ModuleInput`/`ModuleOutput` v1.0) with optional
  JSONL stream events and multi-language module types
- Strict manifest/output validation with stable error codes
- Native runner adapter with enforced timeouts and output limits
- Container (Docker/Podman) and Nix runner adapters via `RunnerRegistry`
- Profiles: desktop, server, and forensic baselines
- Reports: normalized findings, text/JSON output, JSONL audit log
- External tool bridges: nvox, gethisengine, findarat (graceful `skipped`)
- Web UI (axum REST API) and terminal UI (ratatui)
- 16 contract/fault-injection tests
- Full documentation set (architecture, contract, threat model, test plan)

### Changed
- Replaced the flat `src/` implementation with a Cargo workspace
- Migrated all sample modules to the versioned JSON contract
- Rewrote the 5 audit modules for the new contract

### Removed
- Old JSONL stream-only protocol and flat `plugins/` layout

## [0.1.0] - 2026-11-15

### Added
- Initial flat Rust kernel with CLI, plugin manager, doctor, config, JSONL
  protocol, and basic Rust/Go/Python sample plugins
- MIT license and six contributor documentation files
