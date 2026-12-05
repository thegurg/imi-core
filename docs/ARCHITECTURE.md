# Architecture — imi-core

## 1. Goal

Build one modular kernel that runs independent security modules through a
stable, versioned contract, independent of their language or internal design.

## 2. Principles

- **Core depends on the contract, not on module implementation.**
- **Out-of-process first** — a module is a separate process.
- **Fail isolated** — one broken module never stops the scan.
- **Machine-checkable** — manifest, input, and output are validated.
- **Least privilege** — the core is unprivileged; modules declare privileges.
- **Bounded execution** — timeouts and output limits are enforced.
- **Adaptable** — runners are pluggable (native now, container/Nix later).
- **Reproducible** — the same profile and target yield the same report.

## 3. Components

```
+------------------------------- imi-cli ------------------------------------+
| init | modules list | scan | run | doctor | plugin install/remove/new      |
+------------------------------------+---------------------------------------+
                                     |
+------------------------------------v---------------------------------------+
|                                 imi-kernel                                  |
| Registry | Validator | Runner | Profiles | Normalizer | Report | Audit log |
+-------+---------+---------+---------+------------+---------+---------------+
        |         |         |         |            |         |
   manifests   JSON       process   TOML       text/json   JSONL log
                 contract  spawn
                                    |
                           +--------v---------+
                           |  RunnerAdapter   |
                           |  (native / ...)  |
                           +--------+---------+
                                    |
                           +--------v---------+
                           |  module process  |
                           | stdin JSON       |
                           | stdout JSON      |
                           | stderr logs      |
                           +------------------+
```

## 4. Crate responsibilities

| Crate | Responsibility | Does NOT |
|-------|----------------|----------|
| `imi-module-api` | Contract types, versioning, helpers | Execute anything |
| `imi-kernel` | Discovery, validation, execution, reporting, profiles | Contain security checks |
| `imi-cli` | Argument parsing and output | Contain check logic |
| `imi-doctor` | Health checks | Fix modules |
| `imi-installer` | Install/remove/create modules | Run scans |
| `imi-web` | Web UI and REST API | Execute modules directly |
| `imi-tui` | Terminal UI (ratatui) | Contain check logic |

## 5. Scan flow

1. CLI reads arguments: profile, target, format, output.
2. Kernel loads the profile (desktop/server baseline).
3. Registry discovers modules and parses manifests.
4. Validator checks manifests and target compatibility.
5. For each enabled module, the kernel builds a `ModuleInput`.
6. The runner spawns the entrypoint directly (no shell) and writes the input to stdin.
7. The runner waits with a timeout, captures stdout/stderr, enforces limits.
8. The validator parses stdout as `ModuleOutput` (and optional stream events).
9. The normalizer aggregates findings into a `ScanReport`.
10. Reporter renders text/JSON; audit log records execution.
11. CLI returns an exit code (0 ok, 1 findings, 2 execution error).

## 6. Execution rules

- Direct `exec` only — no `sh -c`, no shell interpolation.
- Entrypoints must resolve inside the module directory.
- Every module has a timeout (default 30 s).
- stdout/stderr capped at 1 MiB.
- Non-zero exit is an execution error.
- Invalid JSON or schema mismatch is an execution error.
- A `required` module failure is reported as an error; other modules continue.

## 7. Runner adapters

`RunnerAdapter` is a trait. The `NativeRunner` spawns a local process.
Future adapters (container, Nix, sandbox) implement the same trait and are
selected by the manifest's `runner` field. This realizes the "any language,
any environment" vision without complicating the core.

## 8. Architecture decisions (ADRs)

| ADR | Decision |
|-----|----------|
| ADR-001 | Out-of-process module contract |
| ADR-002 | JSON stdin/stdout with versioned schema |
| ADR-003 | Rust workspace core |
| ADR-004 | Audit-only by default; remediation reserved in contract |
| ADR-005 | Desktop/server profiles as data overlays |
| ADR-006 | Unprivileged core, declared module privileges |
| ADR-007 | Text + JSON reports + JSONL audit log |
| ADR-008 | Native direct-exec first; adapters drop in later |
| ADR-009 | Streaming events extend, never replace, the single-output contract |
| ADR-010 | External tools are wrapped as contract-speaking modules, not forked |
| ADR-011 | TUI and Web UI are presentation layers; no check logic lives in them |
