# imi-core Configuration Guide

## Overview

imi-core uses a flexible configuration system supporting global settings and per-plugin overrides. Configuration is loaded using TOML format.

## 📁 Configuration Files

### Global Configuration (`~/.imi/config.toml`)

Default global config location. Create this file to customize imi-core behavior.

#### Default Configuration

If no config file exists, imi-core uses these defaults:

```toml
# Default imi-core configuration (used when no config file exists)
plugins_dir = "~/.imi/plugins"
default_timeout = 300
default_threads = 4
doctor_on_install = true
show_progress = true
```

#### Custom Configuration Example

```toml
# Custom global configuration
# Plugins directory relative to home or absolute path
plugins_dir = "~/.custom-plugins"

# Increase default timeout to 10 minutes (600 seconds)
default_timeout = 600

# Use 8 threads for parallel plugins
default_threads = 8

# Disable auto doctor check on plugin install
doctor_on_install = false

# Show progress bars (can be disabled for headless environments)
show_progress = true
```

#### Configuration Priority

1. **Command-line flags** (highest priority)
2. **Global config** (`~/.imi/config.toml`)
3. **Per-plugin config** (in manifest.toml or plugin config file)
4. **Built-in defaults** (lowest priority)

### Per-Plugin Configuration

Plugins can have their own configuration overlying the global settings.

#### Plugin Config in Manifest

```toml
# manifest.toml with embedded config
name = "web-recon"
version = "1.0.0"
category = "web"
description = "Web vulnerability scanner"
language = "rust"

[config]
timeout = 120  # Override default (seconds)
threads = 16   # Override default
```

#### Separate Config File

Plugins can also reference an external config file:

```toml
# manifest.toml
name = "web-recon"
category = "web"
language = "rust"
config = "plugin-config.yaml"
```

```yaml
# plugin-config.yaml
timeout: 180
threads: 8
```

### Environment Variables

imi-core supports environment variable overrides for configuration:

| Variable | Purpose | Example |
|----------|---------|---------|
| `IMI_PLUGINS_DIR` | Override plugins directory | `export IMI_PLUGINS_DIR=/opt/plugins` |
| `IMI_DEFAULT_TIMEOUT` | Override default timeout | `export IMI_DEFAULT_TIMEOUT=600` |
| `IMI_DEFAULT_THREADS` | Override default threads | `export IMI_DEFAULT_THREADS=8` |
| `IMI_SKIP_DOCTOR` | Skip doctor on install | `export IMI_SKIP_DOCTOR=true` |

**Example:**
```bash
# Run with overridden settings
IMI_PLUGINS_DIR=/custom/plugins imi-core list

# Or in shell scripts
export IMI_DEFAULT_THREADS=12
imi-core run web/recon --target http://example.com
```

## 🔧 Configuration Fields Explained

### `plugins_dir`

Path where imi-core looks for installed plugins.

- Can be `~` (home directory relative) or absolute path
- Default: `~/.imi/plugins`
- Overridden by `IMI_PLUGINS_DIR` env var

**Example:**
```toml
plugins_dir = "/opt/security/plugins"
```

### `default_timeout`

Maximum execution time for plugins in seconds.

- Applied when plugin doesn't specify its own timeout
- Default: `300` (5 minutes)
- `0` = no timeout (not recommended)

**Example:**
```toml
default_timeout = 600  # 10 minutes
```

### `default_threads`

Number of parallel threads for plugins supporting parallel execution.

- Used by auto mode and parallelizable plugins
- Default: `4`
- Set to `0` or `1` for single-threaded execution

**Example:**
```toml
default_threads = 8
```

### `doctor_on_install`

Automatically run doctor check after plugin installation.

- `true` (default): Run `imi-core doctor` after each install
- `false`: Skip doctor, install faster

**Example:**
```toml
doctor_on_install = false  # Faster installs, manual checks
```

### `show_progress`

Display progress bars during plugin execution.

- `true` (default): Show ASCII/progress bar output
- `false`: Hide progress, output only JSONL messages

**Example:**
```toml
show_progress = false  # Clean output for piping/scripting
```

## 📊 Configuration Loading Order

When imi-core starts, it resolves configuration in this order (last wins):

1. **Command-line arguments** (e.g., `--plugins-dir`, `--timeout`)
2. **Global config** (`~/.imi/config.toml` file)
3. **Environment variables** (`IMI_*` variables)
4. **Built-in defaults** (hardcoded in source)

### Example: Complete Configuration Workflow

```bash
# 1. Default behavior (no config files)
imi-core list
# Uses: built-in defaults

# 2. With global config only
imi-core list
# Uses: ~/.imi/config.toml settings + defaults

# 3. With env vars overriding config
IMI_TIMEOUT=120 imi-core list
# Uses: IMI_TIMEOUT=120 + defaults

# 4. CLI flags overriding everything
imi-core list --plugins-dir /my/plugins
# Uses: /my/plugins only, ignores config/env
```

## 🛠️ Managing Configuration

### Creating Config File

```bash
# Create default config file
imi-core init  # If such command existed, or manually create

# Manual creation
mkdir -p ~/.imi
touch ~/.imi/config.toml
# Edit with your favorite editor
```

### Viewing Current Configuration

Currently, imi-core doesn't have a `config show` command, but you can view effective settings:

```bash
# By observing behavior
imi-core list  # Shows plugins from configured directory

# Or inspect config file directly
cat ~/.imi/config.toml
```

### Updating Configuration

```bash
# Edit the config file
nano ~/.imi/config.toml

# Or recreate from scratch
rm ~/.imi/config.toml
# imi-core will revert to defaults
```

## 🌍 Multi-User Systems

On systems with multiple users:

```toml
# System-wide config (if writable)
# Usually not recommended; use env vars instead

# Per-user config (recommended)
# Located at ~/.imi/config.toml for each user

# Or via environment variables in system profile
# /etc/profile.d/imi.sh
export IMI_PLUGINS_DIR=/shared/plugins
```

## 🔄 Configuration Migration

When updating imi-core versions:

1. **Patch/minor updates**: Usually no config changes needed
2. **Major version**: Check `CHANGELOG.md` for config field changes
3. **New fields**: Added with defaults, backward-compatible
4. **Removed fields**: Emit deprecation warning for 2 versions

### Migration Example

If a new `timeout` field is added:

```toml
# Old config (no timeout field)
plugins_dir = "~/.imi/plugins"
default_threads = 4

# New config (timeout added, default used automatically)
plugins_dir = "~/.imi/plugins"
default_threads = 4
# timeout field omitted - uses default of 300s
```

## 🐛 Troubleshooting Configuration

### Config Not Being Loaded

1. **Check file path**: Ensure config is at `~/.imi/config.toml`
2. **Check permissions**: File must be readable
3. **TOML syntax**: Validate with `toml validate ~/.imi/config.toml`

### Conflicting Settings

When CLI flags conflict with config:

- **CLI always wins** - Use `--flag value` to override
- **Env vars** - `IMI_*` variables override config file
- **Order of precedence**: CLI > Env > Config > Defaults

### Debugging

```bash
# Enable verbose mode (if available)
imi-core --verbose list

# Or check config file directly
cat ~/.imi/config.toml

# Test with defaults only (delete config)
rm ~/.imi/config.toml
imi-core list  # Should use defaults
```

## 📦 Configuration Best Practices

### 1. Use Defaults When Possible
- Only create config file if you need to change settings
- Most users never need to modify configuration

### 2. Environment Variables for Scripting
- Use `IMI_*` env vars for script/ CI/CD overrides
- More flexible than editing config files

### 3. Per-Plugin Config for Specific Needs
- Set `timeout` and `threads` in `manifest.toml` [config] section
- Only affects that specific plugin

### 4. Global Config for System Administration
- Set `plugins_dir` for centralized management
- Set `doctor_on_install = false` for high-volume installations

### 5. Document Custom Configurations
- If sharing imi-core setup, document your config choices
- Help other users understand your configuration

---

*Configuration last updated: November 2024*