# Configuration — imi-core

## 1. Global configuration (`~/.imi/config.toml`)

```toml
modules_dir = "~/.imi/modules"
profiles_dir = "~/.imi/profiles"
default_timeout_ms = 30000
max_output_bytes = 1048576
doctor_on_install = true
show_progress = true
```

If the file does not exist, built-in defaults are used.

## 2. Profiles

Profiles are TOML overlays that select modules and pass configuration.
Two baselines ship with the repository:

- `profiles/desktop-baseline.toml`
- `profiles/server-baseline.toml`
- `profiles/forensic-baseline.toml` (external tool bridges)

```toml
profile = "server-baseline"
target_role = "server"
target_os = "linux"
target_distro = "ubuntu"
target = "https://example.com"          # optional default target
flag_regex = "ctf{.*}"                  # optional default flag regex

[modules.ssh-audit]
enabled = true
required = true

[modules.ssh-audit.config]
sshd_config_path = "/etc/ssh/sshd_config"

[modules.ssh-private-keys-audit]
enabled = true
required = true

[modules.ssh-private-keys-audit.config]
paths = ["/etc/ssh", "/root/.ssh"]
max_depth = 4
```

### External tool bridges

`profiles/forensic-baseline.toml` enables the nvox, gethisengine, and findarat
wrappers. Each wrapper reads its tool from `config.tool` and degrades to
`skipped` when the tool is not on PATH — a scan never fails because an optional
external tool is missing.

```toml
[modules.nvox.config]
tool = "uv run nvox"
flag_format = "ctf{}"
timeout = 120
```

The gethisengine wrapper never passes `--reveal`: decrypted secrets never
enter findings or reports. The findarat wrapper requires explicit opt-in:

```toml
[modules.findarat.config]
authorize = true   # required before any network discovery runs
```

### Sandbox adapters

Set `runner` in a manifest to `bubblewrap` for namespace isolation (no network,
unshared PID/IPC/UTS, read-only root except the module directory). Generate
AppArmor or Docker seccomp profiles from the declared privileges:

```bash
imi-core sandbox profile ssh-audit --modules-dir modules
imi-core sandbox seccomp ssh-audit --modules-dir modules

# Stage a profile locally, or install system-wide (needs root + apparmor_parser)
imi-core sandbox enforce ssh-audit --modules-dir modules
sudo imi-core sandbox enforce ssh-audit --install --modules-dir modules

# Automatically generate/apply seccomp when running in a container
imi-core run container-demo --target test --runner container \
  --image alpine:3.20 --apply-seccomp --modules-dir modules
```

### Web UI data directories

`imi-web` bundles `modules/` and `profiles/` next to the binary at build time
(`crates/imi-web/build.rs` → `target/<profile>/web-data/`). With no flags it
resolves directories relative to the executable, so `./imi-web` works from any
working directory. The Store tab displays the resolved paths, and `/api/paths`
exposes them for scripting.

```bash
./target/release/imi-web                # uses bundled data
imi-web --modules-dir /path/to/modules  # explicit override
imi-web --registry-dir /path/to/catalog # separate registry catalog
```

Web UI authentication (for non-local binding):

```bash
imi-web --bind 0.0.0.0:8080 --token my-secret-token
# clients: Authorization: Bearer my-secret-token
```

### Target templates (Fuzztag-lite)

`--target` accepts templates that expand into multiple concrete targets. The
kernel runs each module once per expansion and merges findings:

```bash
imi-core scan --profile profiles/desktop-baseline.toml \
  --target '{{int(1-10)}}' --modules-dir modules
```

Supported tags: `{{int(a-b)}}`, `{{list(a,b,c)}}`, `{{file(path)}}`, `{{env:VAR}}`.
Multiple tags produce the Cartesian product (limited to 1000 values).

### Workflows

`workflows/*.toml` define sequential module chains. Later steps receive a
`previous_findings` array in their config:

```bash
imi-core workflow list --dir workflows
imi-core workflow run triage-pipeline --target /etc/passwd --dir workflows
```

### Runner selection

Set `runner` in a module manifest to choose an adapter: `native` (default),
`container` (Docker/Podman, image from `RunOptions.image`), or `nix` (uses
`flake.nix` in the module directory). Unknown runners fall back to native
with a `RUNNER_FALLBACK` warning.

### Module profile fields

| Field | Default | Meaning |
|-------|---------|---------|
| `enabled` | `true` | Whether the module runs |
| `required` | `false` | Failure is always reported as an error |
| `config` | `{}` | Passed as `ModuleInput.config` |
| `args` | `[]` | Extra CLI arguments forwarded to the module |

### Target precedence

`--target` CLI flag → profile `target` → none.
`--flag-regex` CLI flag → profile `flag_regex` → none.

## 3. Environment variables

| Variable | Purpose |
|----------|---------|
| `IMI_MODULES_DIR` | Override modules directory (via `--modules-dir` alias in scripts) |
| `IMI_PROFILES_DIR` | Override profiles directory |
| `IMI_TIMEOUT_MS` | Default per-module timeout |
| `IMI_SKIP_DOCTOR` | Skip doctor on install |

## 4. Precedence

1. CLI flags
2. Environment variables
3. Global config file
4. Built-in defaults
5. Profile overlays (per-module)

## 5. CLI examples

```bash
# Use a custom modules directory
imi-core modules list --modules-dir /opt/imi/modules

# Scan with an explicit target and flag regex
imi-core scan --profile profiles/desktop-baseline.toml \
  --target https://example.com --flag-regex 'ctf{.*}'

# Write JSON report and audit log
imi-core scan --profile profiles/server-baseline.toml \
  --format json --output report.json --audit-log audit.jsonl

# Fail on any finding
imi-core scan --profile profiles/desktop-baseline.toml --fail-on-findings
```

## 6. Adding a custom profile

Copy a baseline, change `profile`, `target_role`, and the `[modules.*]`
sections, then run:

```bash
imi-core scan --profile my-profile.toml
```
