# Plugin Development Guide — imi-core

## Overview

A module is a separate executable that obeys the [contract](MODULE_CONTRACT.md).
You can write it in **any language** — Rust, Go, Python, shell, or a compiled
binary — as long as it reads one `ModuleInput` JSON from stdin and writes one
`ModuleOutput` JSON to stdout.

## 1. Scaffold a module

```bash
# Creates modules/<category>/<id>/ with manifest.json + bin/module
./target/release/imi-core plugin new audit my-module --lang python \
  --modules-dir modules

# Check it
./target/release/imi-core doctor my-module --modules-dir modules
```

## 2. Minimal Python module

```python
#!/usr/bin/env python3
import json, sys

def main():
    data = json.loads(sys.stdin.read() or "{}")
    print(json.dumps({
        "contract_version": data.get("contract_version", "1.0"),
        "module_id": data.get("module_id", "my-module"),
        "module_version": "0.1.0",
        "status": "ok",
        "findings": [{
            "id": "MY-001",
            "severity": "info",
            "title": "Module ran",
            "evidence": {"observed": "hello from my-module"},
            "recommendation": "Replace this with a real check."
        }],
        "errors": []
    }))

if __name__ == "__main__":
    main()
```

## 3. Minimal Go module

```go
package main
import ("encoding/json"; "os")

func main() {
    var in map[string]interface{}
    _ = json.NewDecoder(os.Stdin).Decode(&in)
    out := map[string]interface{}{
        "contract_version": "1.0",
        "module_id": "my-module",
        "module_version": "0.1.0",
        "status": "ok",
        "findings": []interface{}{},
        "errors": []interface{}{},
    }
    _ = json.NewEncoder(os.Stdout).Encode(out)
}
```

Build: `go build -o bin/module main.go`, set `"build_cmd"` in the manifest.

## 4. Minimal Rust module

Add `[workspace]` to the module's `Cargo.toml` if it lives inside the imi-core
repository. Use `serde_json` to read stdin and print the output object. Build
with `cargo build --release && cp target/release/my-module bin/module`.

## 5. Manifest reference

See [MODULE_CONTRACT.md](MODULE_CONTRACT.md) §3 for all fields. Key points:

- `id` must be `[a-z0-9-]+`.
- `entrypoint` is relative to the module directory and cannot contain `..`.
- `build_cmd`, `doctor_cmd`, `installer_cmd` are optional shell commands run
  from the module directory during install/doctor.
- `runner` selects the adapter (`native` by default).

## 6. Reading config

Profile configuration is passed in `ModuleInput.config`:

```toml
[modules.my-module.config]
path = "/etc/example.conf"
threshold = 5
```

```python
path = data["config"].get("path", "/etc/example.conf")
```

## 7. Emitting findings

Always include `id`, `severity`, `title`. For audit modules include `evidence`
and `recommendation`. Never put secrets in `evidence` or diagnostics.

## 8. Streaming progress (optional)

Before the final output, emit JSONL lines:

```
{"type":"log","level":"info","msg":"Starting"}
{"type":"progress","percent":50,"msg":"Half done"}
```

The kernel captures these and still requires the final `ModuleOutput`.

## 9. Doctor command

Set `doctor_cmd` to a script that exits 0 when the module is healthy:

```bash
#!/bin/sh
test -x ./bin/module && echo "OK" && exit 0
echo "missing binary" >&2
exit 1
```

## 10. Testing

```bash
# Validate manifest and entrypoint
imi-core doctor my-module --modules-dir modules

# Run directly with a target
imi-core run my-module --target something --modules-dir modules

# Include it in a scan via a profile
[modules.my-module]
enabled = true
```

## 11. Wrapping an external tool

You do not need to rewrite a tool in Rust/Go/Python. Create a thin bridge that
reads `ModuleInput`, invokes the tool CLI, parses its output, and emits
`ModuleOutput` — exactly as `modules/forensic/nvox`, `modules/forensic/gethisengine`,
and `modules/recon/findarat` do. Key rules:

- If the tool is missing, emit `status: "skipped"` with a recoverable
  `TOOL_NOT_FOUND` error — never crash the scan.
- Never pass secrets-bearing flags automatically (e.g. gethisengine `--reveal`).
- Set `doctor_cmd` to check tool availability.

## 12. Runner selection

Set `"runner": "container"` or `"nix"` in the manifest to execute the module
through the corresponding adapter. The kernel falls back to `native` (with a
warning) for unknown runner names.

## 13. Publishing

Push a Git repository containing the module directory with `manifest.json`.
Others install it with:

```bash
imi-core plugin install https://github.com/user/my-module.git
```
