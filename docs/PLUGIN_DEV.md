# imi-core Plugin Development Guide

## Overview

This guide explains how to create plugins for the **imi-core** modular cybersecurity kernel. Plugins extend the kernel's functionality and can be written in **Rust**, **Go**, or **Python**.

## 📋 Plugin Manifest (`manifest.toml`)

Every plugin must have a `manifest.toml` file in its root directory. This file tells imi-core how to load, run, and validate the plugin.

### Required Fields

| Field | Type | Description |
|-------|------|-------------|
| `name` | `String` | Plugin name (unique within category) |
| `version` | `String` | Plugin version (semver recommended) |
| `category` | `String` | Plugin category (e.g., `web`, `pwn`, `crypto`, `triage`) |
| `description` | `String` | Short description of plugin functionality |
| `language` | `String` | Programming language (`rust`, `go`, `python`) |
| `entrypoint` | `String` | Path to executable/script (relative to plugin dir) |
| `args` | `[String]` | Default command-line arguments |

### Optional Fields

| Field | Type | Description |
|-------|------|-------------|
| `build_cmd` | `String` | Command to build/compile the plugin (run during `imi-core plugin install`) |
| `doctor_cmd` | `String` | Command to run plugin's self-diagnosis ( `imi-core doctor`) |
| `installer_cmd` | `String` | Command to run after installation |
| `config` | `String` | Path to plugin-specific config file |

### Example: Rust Plugin

```toml
name = "web-recon"
version = "1.0.0"
category = "web"
description = "Web vulnerability scanner and JWT analyzer"
language = "rust"
entrypoint = "./web-recon"
args = ["target", "threads"]

[build_cmd]
cmd = "cargo build --release && cp target/release/web-recon ."

[doctor_cmd]
cmd = "./web-recon --doctor"
```

### Example: Go Plugin

```toml
name = "scan-target"
version = "0.1.0"
category = "triage"
description = "Binary file triage and analysis"
language = "go"
entrypoint = "./scan-target"
args = ["target"]

[build_cmd]
cmd = "go build -o scan-target main.go"
```

### Example: Python Plugin

```toml
name = "file-analyzer"
version = "1.0.0"
category = "triage"
description = "Static file analyzer and decoder"
language = "python"
entrypoint = "run.py"
args = ["target"]

[build_cmd]
cmd = "echo 'No build needed for Python plugins'"
```

## 🚀 Plugin Development by Language

### Rust Plugins

Rust plugins are compiled binaries that run with full performance.

#### Structure

```
my-plugin/
├── Cargo.toml
├── manifest.toml
└── src/
    └── main.rs
```

#### `Cargo.toml` (minimal)

```toml
[package]
name = "my-plugin"
version = "0.1.0"
edition = "2021"

[dependencies]
imi-core = { path = ".." }  # Or crates.io version
```

#### `src/main.rs` Template

```rust
use imi_core::protocol::{PluginMessage, send_finding, send_log};
use serde::Serialize;

fn main() {
    // Read JSONL messages from stdin
    let messages = imi_core::protocol::read_messages();

    for msg in &messages {
        match msg {
            PluginMessage::Input { target, flag_regex, options } => {
                // Process the target
                println!("{}", send_log(
                    imi_core::protocol::LogLevel::Info,
                    &format!("Starting analysis of: {}", target)
                ));

                // Example: send finding
                if let Some(regex) = flag_regex {
                    println!("{}", send_finding(
                        "Flag pattern matched",
                        &format!("Found pattern matching: {}", regex),
                        Some(imi_core::protocol::FindingSeverity::High)
                    ));
                }
            }
            _ => {}
        }
    }

    // Signal completion
    println!("{}", imi_core::protocol::send_exit(0));
}
```

### Go Plugins

Go plugins are compiled binaries with excellent standard library support.

#### Structure

```
my-plugin/
├── go.mod
├── manifest.toml
└── main.go
```

#### `go.mod` Template

```go
module my-plugin

go 1.21

require imi-core v0.1.0
```

#### `main.go` Template

```go
package main

import (
	"encoding/json"
	"fmt"
	"os"
	"strings"

	imi "imi-core/protocol"
)

func main() {
	// Read JSONL messages from stdin
	decoder := json.NewDecoder(os.Stdin)

	for {
		var line string
		if err := decoder.Scan(&line); err != nil {
			break
		}

		line = strings.TrimSpace(line)
		if line == "" {
			continue
		}

		var msg imi.PluginMessage
		if err := json.Unmarshal([]byte(line), &msg); err != nil {
			fmt.Fprintf(os.Stderr, "Failed to parse message: %v\n", err)
			continue
		}

		switch m := msg.(type) {
		case imi.PluginMessage.Input:
			target := m.Target
			fmt.Fprintf(os.Stdout, imi.SendLog(imi.LogLevelInfo, fmt.Sprintf("Starting analysis of: %s", target)))

		case imi.PluginMessage.Exit:
			// Plugin complete
			return
		}
	}

	// Signal completion
	fmt.Println(imi.SendExit(0))
}
```

### Python Plugins

Python plugins are scripts that are interpreted with `python3`.

#### Structure

```
my-plugin/
├── manifest.toml
├── run.py
└── requirements.txt  # Optional
```

#### `run.py` Template

```python
#!/usr/bin/env python3
"""my-plugin - Python plugin for imi-core"""

import sys
import json
from imi_core.protocol import send_finding, send_log


def main():
    # Read JSONL messages from stdin
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue

        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue

        # Handle input payload
        if msg.get("type") == "input":
            target = msg.get("target", "unknown")
            flag_regex = msg.get("flag_regex")
            options = msg.get("options", {})

            # Log start
            print(send_log("info", f"Starting analysis of: {target}"))

            # Example finding
            if flag_regex:
                print(send_finding(
                    "Flag pattern detected",
                    f"Target: {target}, pattern: {flag_regex}",
                    "high"
                ))

        # Handle exit signal
        elif msg.get("type") == "exit":
            break


if __name__ == "__main__":
    main()
```

## 🩺 Doctor Checks

Each plugin can have a `doctor_cmd` in its manifest that imi-core will execute during `imi-core doctor <category>/<plugin>`.

### Doctor Command Requirements

1. Must be an executable script/binary in the plugin directory
2. Must exit with code 0 on success
3. Can output diagnostic information to stdout/stderr

#### Example: Rust Plugin Doctor

```toml
doctor_cmd = "check-doctor.sh"
```

```bash
#!/bin/bash
# check-doctor.sh
echo "Checking plugin: $PWD"
# Verify binary exists
if [ -x "./web-recon" ]; then
    echo "✓ Binary exists and is executable"
    exit 0
else
    echo "✗ Binary not found or not executable"
    exit 1
fi
```

#### Example: Go Plugin Doctor

```bash
#!/bin/bash
# check-doctor.sh
echo "Running Go plugin diagnostics..."
# Check if binary exists and is recent
if [ -x "./scan-target" ]; then
    file_age=$(stat -c %Y ./scan-target)
    now=$(date +%s)
    age_days=$(( (now - file_age) / 86400 ))
    if [ "$age_days" -lt 1 ]; then
        echo "✓ Binary is up to date"
        exit 0
    else
        echo "⚠ Binary is $age_days days old"
        exit 0  # Warning but not failure
    fi
else
    echo "✗ Binary not found"
    exit 1
fi
```

#### Example: Python Plugin Doctor

```bash
#!/bin/bash
# check-doctor.sh
echo "Checking Python plugin: $PWD"
# Verify Python script exists and is readable
if [ -f "run.py" ]; then
    python3 -c "import py_compile; py_compile.compile('run.py')" 2>/dev/null
    if [ $? -eq 0 ]; then
        echo "✓ Python script compiles successfully"
        exit 0
    else
        echo "✗ Python script has syntax errors"
        exit 1
    fi
else
    echo "✗ run.py not found"
    exit 1
fi
```

## 🔌 Communication Protocol (JSONL)

All plugins communicate with the core using **JSON Lines** format. Each line is a valid JSON object with a `type` field.

### Message Types

| Type | Direction | Description |
|------|-----------|-------------|
| `input` | Core → Plugin | Initial payload with target, regex, options |
| `log` | Plugin → Core | Informational messages (info/warn/error) |
| `progress` | Plugin → Core | Progress updates (0-100%) |
| `finding` | Plugin → Core | Security findings, flags, vulnerabilities |
| `exit` | Plugin → Core | Completion signal |

### Message Formats

#### Input (Core → Plugin)

```json
{"type": "input", "target": "https://example.com", "flag_regex": "CTF\{.*?\}", "options": {"threads": 50}}
```

#### Log (Plugin → Core)

```json
{"type": "log", "level": "info", "msg": "Starting scan of example.com"}
```

#### Progress (Plugin → Core)

```json
{"type": "progress", "percent": 45, "msg": "Checked 20/45 paths"}
```

#### Finding (Plugin → Core)

```json
{"type": "finding", "title": "Exposed .env", "data": "DB_PASS=CTF{...}", "severity": "high"}
```

#### Exit (Plugin → Core)

```json
{"type": "exit", "code": 0}
```

## 📦 Plugin Distribution

### Publishing to Registry

Plugins can be published and installed via Git URLs:

```bash
imi-core install https://github.com/your-org/my-plugin.git
```

### Local Plugins

Plugins can also be installed from local directories:

```bash
imi-core install ./local-plugin-directory
```

### Plugin Repository Structure

```
my-plugin-repo/
├── README.md
├── my-plugin/
│   ├── manifest.toml
│   ├── main.rs (or main.go, run.py)
│   ├── LICENSE
│   └── docs/
│       └── PLUGIN_DEV.md
├── Makefile
└── .github/
    └── workflows/
        └── ci.yml  # Continuous integration
```

## 🛡️ Best Practices

### 1. Error Handling
- Always exit with code 0 on successful completion
- Use `finding` messages to report errors, don't exit non-zero unless critical
- Provide meaningful error messages in `log` type messages

### 2. Memory & Resources
- Clean up temporary files
- Don't leak file descriptors
- Handle signals gracefully (especially SIGINT/SIGTERM)

### 3. Protocol Compliance
- Always send JSONL output to stdout
- Never mix plain text with JSONL on stdout (use stderr for diagnostics)
- Send `exit` message type when complete

### 4. Security
- Sanitize all inputs
- Don't expose sensitive data in logs
- Use environment variables for secrets, not command-line arguments

### 5. Testing
- Test with various input types
- Test doctor check independently
- Test edge cases (empty inputs, very long inputs, invalid JSON)

## 🐛 Debugging Plugins

### Common Issues

1. **Plugin doesn't start**
   - Check `manifest.toml` exists and is valid TOML
   - Verify `entrypoint` path is correct
   - Check file permissions (must be executable for binaries)

2. **No output from plugin**
   - Ensure plugin writes to stdout, not just stderr
   - Verify JSONL format is correct
   - Check if plugin is waiting for input

3. **Doctor check fails**
   - Verify `doctor_cmd` is executable
   - Check doctor script permissions (`chmod +x doctor-script`)
   - Ensure doctor script exits with correct code

4. **JSON parse errors in core**
   - Ensure plugin only outputs valid JSON lines to stdout
   - Use stderr for any non-JSON diagnostic output
   - Send exactly one JSON object per line

### Debug Commands

```bash
# Run plugin with verbose output
imi-core run <category>/<plugin> --target <target> -v

# Doctor check
imi-core doctor <category>/<plugin>

# Test plugin directly
./target/release/imi-core run <category>/<plugin> --target <target>
```

## 📄 Plugin License

Each plugin should have its own license. Common choices:

- **MIT**: Permissive, compatible with imi-core
- **GPL-3.0**: Copyleft, if modifications are distributed
- **Apache-2.0**: Permissive with patent protection

Example `LICENSE` file:

```
MIT License

Copyright (c) 2024 Your Name

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions...
```

## 🔧 Adding a New Language

To add support for a new programming language:

1. **Add execution logic** in `src/manager.rs` `execute_plugin()` function
2. **Update CLI** in `src/cli.rs` if needed
3. **Update Makefile** `plugin-new` target for the new language
4. **Test** with a simple "Hello World" plugin

### Minimal Execution Pattern

For any language, the plugin must:
1. Read JSONL from stdin
2. Process the input payload
3. Write JSONL messages to stdout
4. Send `exit` message type when complete

Example skeleton for any language:

```
#!/usr/bin/language  # or equivalent

# Read all input from stdin
while (line = readline(stdin)) != null:
    # Parse JSON
    msg = parse_json(line)
    
    # Handle input
    if msg.type == "input":
        process(msg.target, msg.options)
    
    # Output results
    print(json.dumps(output_msg))
    
    # Exit on signal
    if msg.type == "exit":
        break
```

## 📚 Additional Resources

- [JSONL Specification](https://jsonl.org/)
- [Rust FFI Guide](https://rust-lang.github.io/guides/ffi.html)
- [Go JSON Handling](https://github.com/golang/go/wiki/JSON)
- [Python JSON Module](https://docs.python.org/3/library/json.html)

---

*Happy plugin development! 🎯*