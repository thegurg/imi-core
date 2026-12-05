# Contributing to imi-core

## 1. Development setup

```bash
git clone <your-fork> imi-core
cd imi-core
make build
make test
```

Requirements: Rust 1.70+, Go 1.21+ (for Go modules), Python 3.10+ (for Python modules).

## 2. Repository layout

```
crates/
  imi-module-api/   # contract types
  imi-kernel/       # core engine
  imi-cli/          # CLI binary (imi-core)
  imi-doctor/       # health checks
  imi-installer/    # plugin management
  imi-web/          # web UI
modules/            # first-party modules
profiles/           # scan profiles
docs/               # documentation
tests/              # contract/integration tests
```

## 3. Workflow

1. Fork and create a feature branch.
2. Make changes; keep crate boundaries clean (core depends on contract, not modules).
3. Run `cargo fmt`, `cargo check --workspace`, `make test`.
4. If you change the contract, update `docs/MODULE_CONTRACT.md` and bump
   `CONTRACT_VERSION` only for breaking changes.
5. Open a PR with a clear description.

## 4. Adding a module

Use `imi-core plugin new <category> <id> --lang <language>` and follow
[PLUGIN_DEV.md](PLUGIN_DEV.md). Add a manifest, a working entrypoint, and a
profile entry. Verify with `imi-core doctor <id>`.

## 5. Code style

- `cargo fmt` is mandatory.
- No `sh -c` in kernel code; direct exec only.
- Public API items need doc comments.
- Errors use `Result<T, String>` or `anyhow::Result` with clear messages.
- All manifest/output validation must return stable error codes.

## 6. Testing requirements

- Unit tests for new pure logic.
- Contract test for any new message type.
- Fault-injection test for new runner behavior.
- Update `docs/TEST_PLAN.md` when adding tests.

## 7. Commit messages

Use conventional prefixes: `feat:`, `fix:`, `docs:`, `test:`, `refactor:`.

## 8. Code of conduct

See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

## 9. License

By contributing you agree that your work is licensed under the MIT License.
