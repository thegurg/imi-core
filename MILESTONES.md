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

## M3 — Module repository (next)
- [ ] Create `/home/persius/dev/imi-modules` repository skeleton
- [ ] Copy current 13 modules + registry into it
- [ ] Add `sync-from-imi-core.sh` helper
- [ ] Keep `imi-core/modules/` for development; document migration
- [ ] Teach `plugin install` to resolve registry ids → Git URLs

## M4 — Hardening & quality
- [ ] Secret-redaction filters in reports (T4)
- [ ] Module signature / hash verification (T6)
- [ ] Golden JSON report fixtures
- [ ] Contract fuzzing
- [ ] Web UI auth token (`--token`) for non-local binding
- [ ] Persist web reports across restarts (already saved to `reports/`; add API reload)

## M5 — Runs & isolation
- [ ] Verify container adapter end-to-end with a real image
- [ ] Verify Nix adapter with a real flake
- [ ] cgroups CPU/memory limits
- [ ] seccomp/AppArmor profiles

## M6 — Extended packs
- [ ] More CTF modules (RSA, pwn, rev solvers)
- [ ] More forensic bridges (binwalk, exiftool, steghide)
- [ ] Network pack: active scans with explicit authorization flags
- [ ] Compliance mapping (CIS baseline) as a report layer

## Non-goals (for now)
- [-] Automatic remediation / `apply` mode (contract reserves the fields)
- [-] EDR/SIEM replacement
- [-] Full cross-distro hardening matrix
