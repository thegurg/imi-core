# imi-core API Reference

## Core Module (`imi-core`)

### Constants

| Constant | Type | Description |
|----------|------|-------------|
| `VERSION` | `&str` | Core version string, e.g., `"0.1.0"` |

### Functions

#### `init() -> Result<(), String>`

Initialize imi-core system.

**Returns:**
- `Ok(())` - Successfully initialized
- `Err(String)` - Failed to create directories

**Example:**
```rust
use imi_core::init;

fn main() {
    if let Err(e) = init() {
        eprintln!("Failed to initialize: {}", e);
        std::process::exit(1);
    }
    println!("IMI Core ready");
}
```

#### `PluginManager::new(plugins_dir: PathBuf) -> Self`

Create a new plugin manager with custom plugins directory.

**Parameters:**
- `plugins_dir` - Path to plugins directory

**Example:**
```rust
use imi_core::manager::PluginManager;
use std::path::PathBuf;

let manager = PluginManager::new(PathBuf::from("~/.my-plugins"));
```

#### `PluginManager::default_manager() -> Self`

Create a manager with the default plugins directory (`~/.imi/plugins`).

**Returns:**
- Plugin manager instance

**Example:**
```rust
use imi_core::manager::PluginManager;

let manager = PluginManager::default_manager();
```

#### `Manager::list_plugins(&self) -> Vec<PluginManifest>`

List all installed plugins.

**Returns:**
- Vector of `PluginManifest` structs

**Example:**
```rust
use imi_core::manager::PluginManager;

let manager = PluginManager::default_manager();
let plugins = manager.list_plugins();

for plugin in &plugins {
    println!("{} v{} - {}", plugin.name, plugin.version, plugin.category);
}
```

#### `Manager::list_by_category(&self, category: &str) -> Vec<PluginManifest>`

List plugins filtered by category.

**Parameters:**
- `category` - Category name to filter by

**Returns:**
- Filtered list of plugins

**Example:**
```rust
let web_plugins = manager.list_by_category("web");
```

#### `Manager::install(&mut self, source: &str) -> Result<(), String>`

Install a plugin from a Git URL or local path.

**Parameters:**
- `source` - Git URL (https://, git@) or local filesystem path

**Returns:**
- `Ok(())` - Successfully installed
- `Err(String)` - Installation failed

**Example:**
```rust
use imi_core::manager::PluginManager;

let mut manager = PluginManager::default_manager();
if let Err(e) = manager.install("https://github.com/user/plugin.git") {
    eprintln!("Installation failed: {}", e);
}
```

#### `Manager::remove(&mut self, plugin_spec: &str) -> Result<(), String>`

Remove an installed plugin.

**Parameters:**
- `plugin_spec` - Plugin in format `category/plugin_name` or just `plugin_name`

**Returns:**
- `Ok(())` - Successfully removed
- `Err(String)` - Removal failed (plugin not found)

**Example:**
```rust
let mut manager = PluginManager::default_manager();
if let Err(e) = manager.remove("web/web-recon") {
    eprintln!("Failed to remove: {}", e);
}
```

#### `Manager::run(&self, category: &str, plugin_name: &str, target: &str, flag_format: Option<&str>, options: &[String]) -> Result<(), String>`

Run a specific plugin with a target.

**Parameters:**
- `category` - Plugin category
- `plugin_name` - Plugin name
- `target` - Target to analyze/scan
- `flag_format` - Optional flag regex
- `options` - Additional key=val options

**Returns:**
- `Ok(())` - Plugin executed
- `Err(String)` - Execution failed

**Example:**
```rust
let mut manager = PluginManager::default_manager();
if let Err(e) = manager.run("web", "web-recon", "https://example.com", Some("CTF\\{.*\\}"), vec!["--opt key=val"]) {
    eprintln!("Plugin failed: {}", e);
}
```

#### `Manager::doctor(&self, category: &str, plugin_name: &str) -> Result<DoctorResult, String>`

Run doctor check on a plugin.

**Parameters:**
- `category` - Plugin category
- `plugin_name` - Plugin name

**Returns:**
- `Ok(DoctorResult)` - Doctor check results
- `Err(String)` - Doctor check failed

**Example:**
```rust
let mut manager = PluginManager::default_manager();
if let Ok(doctor_result) = manager.doctor("web", "web-recon") {
    doctor_result.print_report();
}
```

### Doctor Module

#### `struct DoctorCheck`

Individual doctor check result.

| Field | Type | Description |
|-------|------|-------------|
| `name` | `String` | Check name |
| `passed` | `bool` | Whether check passed |
| `details` | `String` | Human-readable details |

#### `struct DoctorResult`

Overall doctor check result.

| Field | Type | Description |
|-------|------|-------------|
| `plugin_name` | `String` | Plugin name |
| `checks` | `Vec<DoctorCheck>` | Individual check results |
| `overall_passed` | `bool` | Whether all checks passed |

#### `DoctorResult::check(plugin_dir: &PathBuf) -> Self`

Run doctor check on a plugin directory.

**Parameters:**
- `plugin_dir` - Path to plugin directory

**Returns:**
- Complete doctor result

**Example:**
```rust
use imi_core::doctor::DoctorResult;
use std::path::PathBuf;

let manager = imi_core::manager::PluginManager::default_manager();
let result = DoctorResult::check(&manager.plugins_dir.join("web").join("web-recon"));
result.print_report();
```

#### `DoctorResult::print_report(&self)`

Print the doctor report in formatted output.

**Example:**
```rust
let result = DoctorResult::check(&plugin_dir);
result.print_report();
```

### Protocol Module

#### `enum PluginMessage`

Main message enum for core-plugin communication.

| Variant | Description |
|---------|-------------|
| `Input { target, flag_regex, options }` | Initial input payload |
| `Log { level, msg }` | Log message |
| `Progress { percent, msg }` | Progress update |
| `Finding { title, data, severity } | Security finding |
| `Exit { code }` | Completion signal |

#### `struct PluginOptions`

Plugin execution options.

| Field | Type | Description |
|-------|------|-------------|
| `threads` | `Option<u32>` | Number of parallel threads |
| `timeout` | `Option<u32>` | Execution timeout (seconds) |
| `any` | `Option<String>` | Additional options |

#### `enum LogLevel`

Log severity levels.

| Variant | Description |
|---------|-------------|
| `Info` | Informational |
| `Warn` | Warning |
| `Error` | Error |

#### `enum FindingSeverity`

Finding severity levels.

| Variant | Description |
|---------|-------------|
| `Low` | Low severity |
| `Medium` | Medium severity |
| `High` | High severity |
| `Critical` | Critical severity |

#### Message Generation Functions

| Function | Description |
|----------|-------------|
| `send_input(target: &str, flag_regex: Option<&str>, options: &PluginOptions) -> String` | Create input message |
| `send_log(level: LogLevel, msg: &str) -> String` | Create log message |
| `send_progress(percent: u8, msg: &str) -> String` | Create progress message |
| `send_finding(title: &str, data: &str, severity: Option<FindingSeverity>) -> String` | Create finding message |
| `send_exit(code: i32) -> String` | Create exit message |

#### `parse_message(line: &str) -> Option<PluginMessage>`

Parse a single JSON line into a `PluginMessage`.

**Parameters:**
- `line` - Single JSON line (without surrounding whitespace requirements)

**Returns:**
- `Some(PluginMessage)` - Successfully parsed
- `None` - Failed to parse (empty or invalid JSON)

**Example:**
```rust
use imi_core::protocol::parse_message;

if let Some(msg) = parse_message(r#"{"type": "input", "target": "test"}"#) {
    println!("Parsed: {:?}", msg);
}
```

#### `read_messages() -> Vec<PluginMessage>`

Read all JSONL messages from stdin.

**Returns:**
- Vector of parsed messages

**Example (in plugin main):**
```rust
use imi_core::protocol::read_messages;

let messages = read_messages();
for msg in &messages {
    // Process each message
}
```

#### `read_next_message() -> Option<PluginMessage>`

Read the next available message from stdin (non-blocking for first available).

**Returns:**
- `Some(PluginMessage)` - First available message
- `None` - No messages available

#### Output Generation Functions (convenience)

These functions serialize `PluginMessage` to JSON strings:

- `send_input()` - Serialize input message
- `send_log()` - Serialize log message  
- `send_progress()` - Serialize progress message
- `send_finding()` - Serialize finding message
- `send_exit()` - Serialize exit message

### Config Module

#### `struct Config`

Global imi-core configuration.

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `plugins_dir` | `PathBuf` | `~/.imi/plugins` | Base plugins directory |
| `default_timeout` | `u64` | `300` | Default plugin timeout (seconds) |
| `default_threads` | `u32` | `4` | Default thread count |
| `doctor_on_install` | `bool` | `true` | Auto-run doctor on install |
| `show_progress` | `bool` | `true` | Show progress bars |

**Example Config:**
```toml
# ~/.imi/config.toml
plugins_dir = "~/.my-plugins"
default_timeout = 600
default_threads = 8
doctor_on_install = false
show_progress = true
```

#### `load_config() -> Result<Config, String>`

Load configuration from default location (`~/.imi/config.toml`).

**Returns:**
- `Ok(Config)` - Successfully loaded
- `Err(String)` - Failed to load/parse

**Example:**
```rust
use imi_core::config::load_config;

if let Ok(config) = load_config() {
    println!("Plugins dir: {:?}", config.plugins_dir());
    println!("Default timeout: {}s", config.default_timeout);
}
```

#### `struct PluginConfig`

Per-plugin configuration overlay.

| Field | Type | Description |
|-------|------|-------------|
| `plugin` | `String` | Plugin name |
| `timeout` | `Option<u64>` | Override default timeout |
| `threads` | `Option<u32>` | Override default threads |
| `env` | `Option<Vec<(String, String)>>` | Environment variables |
| `workdir` | `Option<String>` | Working directory (relative to plugin) |

#### `merge_config(global: &Config, plugin: &PluginConfig) -> Config`

Merge global config with plugin-specific overrides.

**Returns:**
- Merged configuration

**Example:**
```rust
use imi_core::config::{merge_config, load_config, get_plugin_config};

let config = load_config().unwrap();
let plugin_config = get_plugin_config(&config, "web-recon");
let merged = merge_config(&config, &plugin_config);
```

#### `get_plugin_config(config: &Config, plugin_name: &str) -> PluginConfig`

Get configuration for a specific plugin.

**Returns:**
- PluginConfig instance (with defaults filled in)

**Example:**
```rust
let plugin_cfg = get_plugin_config(&config, "web-recon");
if let Some(timeout) = plugin_cfg.timeout {
    println!("Plugin has custom timeout: {}s", timeout);
}
```

### CLI Module

#### `run() -> Result<(), String>`

Main CLI entry point. Parses arguments and dispatches to subcommands.

**Returns:**
- `Ok(())` - CLI completed successfully
- `Err(String)` - CLI error

**Example (as binary):**
```bash
imi-core list
imi-core install https://github.com/user/plugin.git
imi-core run web/web-recon --target https://example.com
imi-core doctor web/web-recon
imi-core auto /path/to/target
```

#### `main_cli()`

Alternative entry point that runs the CLI and exits with code 1 on error.

**Example:**
```rust
use imi_core::cli::main_cli;

fn main() {
    let result = main_cli();
    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}
```

#### `Subcommand` enum

Available CLI commands:

| Variant | Arguments | Description |
|---------|-----------|-------------|
| `List { category: Option<String> }` | --category filter | List all plugins |
| `Install { source: String }` | source URL/path | Install plugin |
| `Remove { plugin: String }` | category/plugin_name | Remove plugin |
| `Run { plugin: String, target: String, flag_format: Option<String>, options: Vec<String> }` | Run plugin with target |
| `Doctor { plugin: String }` | category/plugin_name | Doctor check |
| `Auto { target: String, flag_format: Option<String> }` | Auto-detect and run |

### Runner Module

#### `struct PluginRunner`

Main plugin execution handler.

**Fields:**
- `plugin_dir: PathBuf` - Plugin directory path
- `manifest: PluginManifest` - Plugin metadata
- `timeout: u64` - Execution timeout

**Methods:**
- `new(plugin_dir: PathBuf, manifest: PluginManifest) -> Self` - Create new runner
- `run(&mut self, target: &str, flag_format: Option<&str>, options: &[String]) -> Result<Vec<PluginMessage>, String>` - Execute plugin

**Example:**
```rust
use imi_core::{manager::PluginManifest, runner::PluginRunner};
use std::path::PathBuf;

let manifest = PluginManifest {
    name: "web-recon".to_string(),
    version: "1.0.0".to_string(),
    category: "web".to_string(),
    description: "Web scanner".to_string(),
    language: "rust".to_string(),
    build_cmd: None,
    entrypoint: "./web-recon".to_string(),
    args: vec!["target".to_string()],
    doctor_cmd: None,
    installer_cmd: None,
};

let runner = PluginRunner::new(PathBuf::from("plugins/web/web-recon"), manifest);
let messages = runner.run("https://example.com", None, &vec![])?;
```

## Project Maintenance

### Versioning

imi-core follows [Semantic Versioning](https://semver.org/) (MAJOR.MINOR.PATCH).

- **MAJOR**: Incompatible API changes
- **MINOR**: New functionality, backward-compatible
- **PATCH**: Bug fixes, backward-compatible

### Release Checklist

- [ ] Run `cargo test` - all tests pass
- [ ] Run `cargo build --release` - clean build
- [ ] Update `CHANGELOG.md` with new changes
- [ ] Tag release: `git tag v0.x.y`
- [ ] Push tag and changelog
- [ ] Update README if needed

### Supported Rust Versions

- **Stable**: Rust 1.70+
- **Tested on**: Linux (Ubuntu 22.04, Debian 12)
- **Cross-compilation**: Supported via `cross` cargo tool

### Deprecation Policy

- Deprecated features will be marked in documentation
- Deprecated features remain functional for 2 major versions
- Removal of deprecated features follows semver major version bump

### Security Policy

- Security issues should be reported via GitHub Issues
- Critical security fixes released within 48 hours
- Maintainers will verify and patch reported vulnerabilities