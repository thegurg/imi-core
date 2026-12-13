# Test Plan — imi-core

## 1. Goal

Verify module discovery, contract compliance, fault isolation, normalized
reporting, and profile behavior.

## 2. Test levels

| Level | Purpose | Where |
|-------|---------|-------|
| Unit | Parsing, validation, normalization | `crates/*/src` `#[cfg(test)]` |
| Contract | Input/output compatibility | `crates/imi-kernel/tests/contract.rs` |
| Integration | Real module execution via runner | contract tests |
| Fault injection | Timeout, bad JSON, nonzero exit, ID mismatch | contract tests |
| Security | Path traversal, entrypoint escape, secret rules | contract tests + review |
| Manual | Real scan, doctor, web UI | this document |

## 3. Current suite (31 tests + WebSocket/analytics/UI manual checks)

`imi-module-api` (3):
- contract version stability
- input round-trip
- stream event serialization

`imi-kernel` (11):
- loads_profile
- discovers_module_manifest
- run_scan_with_fake_module
- run_scan_handles_invalid_json_output
- run_scan_handles_timeout
- run_scan_handles_nonzero_exit
- discover_rejects_invalid_manifest_id
- run_scan_rejects_output_module_id_mismatch
- stream_events_are_captured
- progress_events_are_emitted
- real_audit_modules_are_discovered_and_valid
- runner_registry_has_builtin_adapters
- unknown_runner_falls_back_to_native
- missing_container_engine_degrades_gracefully
- nix_runner_without_flake_reports_missing_shell
- golden_report_fixture_matches
- contract_fuzzing_malformed_outputs (11 malformed contract payloads)
- templated_target_runs_module_per_expansion

`imi-kernel` unit tests (10): redaction, SHA-256 hashing, contract version
stability, streaming events, input round-trip, and templating (int/list/env,
Cartesian product, plain strings).

Manual M8 checks: web Store install/remove, `workflow list|run`, templated
scan target producing one finding per expansion.

Manual M9 checks: WebSocket `/ws/scan` receives scan_started/module_started/
module_finished/scan_finished events; `url-classifier` and `log-anomaly`
produce findings on sample inputs.

Manual M10 checks: profile cards render with descriptions/module lists;
Start → live event log → inline summary; Stop produces skipped modules and a
report; "Open full report" jumps to Reports with the right report selected.

## 4. Manual verification

```bash
make release
make test

./target/release/imi-core modules list --modules-dir modules
./target/release/imi-core scan --profile profiles/desktop-baseline.toml --modules-dir modules
./target/release/imi-core doctor ssh-audit --modules-dir modules
./target/release/imi-core run web-recon --target https://example.com --modules-dir modules
make web   # http://127.0.0.1:8080; test /api/health, /api/modules, POST /api/scan
make tui   # Tab views, j/k, Enter=doctor, s=scan, q=quit

# External bridges degrade to 'skipped' when tools are absent
./target/release/imi-core scan --profile profiles/forensic-baseline.toml \
  --modules-dir modules
```

## 5. Acceptance criteria

- All tests pass.
- All 8 shipped modules are discovered with valid manifests.
- A fault-injected module (timeout / bad JSON / nonzero exit) produces an
  execution error while other modules continue.
- Reports contain findings with `id`, `severity`, `title`, and context.
- Doctor reports healthy for all shipped modules.
- Web UI `/api/health` and `/api/modules` respond successfully.

## 6. Future tests

- Container/Nix runner adapters (once implemented)
- Secret-redaction filters
- Golden JSON report fixtures
- Fuzzing of contract parsing
