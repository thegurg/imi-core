# imi-core — Milestones & TODO

Status legend: `[x]` done · `[ ]` planned · `[-]` deferred

## M0 — Unified kernel ✅
- [x] Cargo workspace: module-api, kernel, cli, doctor, installer, web, tui
- [x] Versioned contract v1.0 with validation and error codes
- [x] Native runner with enforced timeouts and output limits
- [x] Profiles, reports, audit log
- [x] 5 audit + 3 sample modules
- [x] Documentation set + MIT license

## M1 — Ecosystem bridges ✅
- [x] External tool bridges: nvox, gethisengine, findarat
- [x] Container and Nix runner adapters with fallback
- [x] Forensics profile
- [x] CTF decoder-chain and utility seeds modules
- [x] UI foundations: REST API + TUI list

## M2 — Interfaces ✅
- [x] Full static Web UI (dashboard, modules, scan, reports, doctor)
- [x] Live scan progress via REST polling
- [x] TUI report viewer, config view, module detail + doctor pane
- [x] `report` CLI command
- [x] GitHub Actions CI
- [x] Module registry index (`modules/index.toml`)
- [x] Milestones and separate-repo plan

## M3 — Module repository ✅
- [x] Create `/home/persius/dev/imi-modules` repository skeleton
- [x] Copy modules + registry into it
- [x] Add `sync-from-imi-core.sh` helper
- [x] Keep `imi-core/modules/` for development; document migration
- [x] Teach `plugin install <id>` to resolve registry ids (via `--registry-dir`)

## M4 — Hardening & quality ✅
- [x] Secret-redaction filters in reports (T4)
- [x] Module entrypoint SHA-256 verification (T6)
- [x] Golden JSON report fixture test
- [x] Contract fuzzing test (11 malformed outputs)
- [x] Web UI auth token (`--token`)
- [x] Persist web reports across restarts (loaded from `reports/` on startup)

## M5 — Runs & isolation
- [x] Container adapter resource limits (`memory_mb`, `cpus` → `--memory`, `--cpus`)
- [x] Graceful degradation tests for missing container/nix runtimes
- [x] Container adapter verified end-to-end with Docker + `alpine:3.20` (`container-demo` module)
- [x] Nix adapter verified end-to-end on NixOS host via SSH (`nix-demo` module)
- [x] AppArmor profile generation (`imi-core sandbox profile <id>`)
- [x] Docker seccomp profile generation (`imi-core sandbox seccomp <id>`)
- [x] Bubblewrap adapter (network/PID/IPC/UTS isolation) verified end-to-end

## M6 — Extended packs ✅
- [x] CTF: `rsa-check` (small e, Fermat, common modulus, Wiener) + `decoder-chain`
- [x] Forensic bridges: exiftool, binwalk, nvox, gethisengine
- [x] Network discovery requires explicit `authorize = true` in profile config
- [x] CIS control mapping via `imi-core report --compliance`
- [x] pwn: `checksec` (NX, PIE, RELRO, canary, dangerous imports)
- [x] rev: `triage` (magic, entropy, strings, flag search)

## M7 — Follow-ups ✅
- [x] `sandbox enforce <id>` writes AppArmor profile (staging or `--install` with root)
- [x] Container adapter auto-generates and applies seccomp via `--apply-seccomp`
- [x] Exploit helpers: `rop-gadget` search, `libc-identify` with bundled database

Verified seccomp-in-container on both local Docker and the test laptop (podman-docker).
AppArmor profile preprocessing verified on the test laptop with `apparmor_parser 4.1.8`
after installing the `apparmor` package. Actual enforcement loading is blocked by that
host's kernel not mounting the AppArmor securityfs (documented environment limit).

## Audit (2026-12-06)
- [x] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets` clean
- [x] Build clean, 26 tests passing
- [x] All 21 module doctor checks pass
- [x] All 3 profiles scan with 0 execution errors
- [x] Web UI: auth, all endpoints, scan job, progress, reports, doctor verified
- [x] TUI smoke, registry, compliance mapping, docs presence verified
- [x] Fixed clippy warnings, container-demo baseline timeout, and AppArmor profile syntax (`deny network,`)

## M8 — Borrowed ecosystem ideas ✅
- [x] Web UI **Store** tab: browse registry, install/remove modules by id
- [x] Workflow orchestration: sequential module chains with shared findings
  (`imi-core workflow list|run`, 2 shipped workflows)
- [x] Fuzztag-lite templating: `{{int(a-b)}}`, `{{list(...)}}`, `{{file(...)}}`,
  `{{env:VAR}}` expanded in scan targets (one module run per expansion)

Ideas from Yakit/Yaklang (AGPL) reimplemented from scratch under MIT; no code copied.

## M9 — Live progress + analytics ✅
- [x] WebSocket `/ws/scan` streams ScanEvents live to the web UI (REST polling kept as fallback)
- [x] Analytics pack: `url-classifier` (heuristic URL risk) and `log-anomaly` (volume/auth/injection patterns)
- [x] New `analytics` module type in the contract

Ideas from the SUTD projects (NSL-KDD / URL classification) reimplemented as
dependency-free heuristic modules under MIT.

## M10 — Scan UX ✅
- [x] Guided 3-step Scan page: profile cards, target help + example chips, flag regex help
- [x] "What will run" preview from profile module list
- [x] Human-readable live progress with event log; raw JSON behind Debug toggle
- [x] Inline severity summary + top findings after scan with "Open full report" button
- [x] Stop button with cancellable scan (`run_scan_with_progress_cancellable`)
- [x] Rich profiles API (`description`, role, module list) + `/api/profiles/:name`
- [x] Clear empty/error states

## Non-goals (for now)
- [-] Automatic remediation / `apply` mode (contract reserves the fields)
- [-] EDR/SIEM replacement
- [-] Full cross-distro hardening matrix
