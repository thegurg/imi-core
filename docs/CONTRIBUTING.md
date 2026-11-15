# imi-core Contributing Guide

## � Thank You for Contributing!

We love your interest in helping make imi-core better! This guide will help you get started with contributing.

## 📋 Table of Contents

1. [Code of Conduct](#code-of-conduct)
2. [Development Setup](#development-setup)
3. [How to Contribute](#how-to-contribute)
4. [ Coding Standards](#coding-standards)
5. [Testing Guidelines](#testing-guidelines)
6. [Pull Request Process](#pull-request-process)
7. [Release Process](#release-process)
8. [License](#license)

---

## 📜 Code of Conduct

### Our Pledge

We, as contributors and maintainers, pledge to make participation in this project a harassment-free experience for everyone, regardless of age, body size, visible or invisible disability, ethnicity, sex characteristics, gender identity and expression, level of experience, education, socio-economic status, nationality, personal appearance, race, religion, or sexual identity and orientation.

### Our Standards

Examples of behavior that contributes to a positive environment:

- Using welcoming and inclusive language
- Being respectful of differing viewpoints and experiences
- Gracefully accepting constructive criticism
- Focusing on what is best for the community
- Showing empathy toward other community members

Examples of unacceptable behavior:

- Harassment of any kind
- Trolling, insulting/derogatory comments, or personal attacks
- Public or private discrimination
- Publishing others' private information without explicit permission
- Sexual language or imagery in professional settings
- Other conduct which could reasonably be considered inappropriate in a professional setting

### Enforcement

Project maintainers have the right to remove, edit, or reject comments, commits, code, issues, and other contributions that are not aligned with this Code of Conduct. They may also ban temporarily or permanently any contributor for other behaviors they deem inappropriate, threatening, or offensive.

### Scope

This code of conduct applies within all project spaces, including but not limited to: source code repository, issue trackers, documentation, and mailing lists. It also applies when an individual is representing the project in public spaces.

For more information, see [https://www.contributor-covenant.org/version/2/1/code_of_conduct/](https://www.contributor-covenant.org/version/2/1/code_of_conduct/)

---

## 🛠️ Development Setup

### Prerequisites

| Tool | Version | Purpose |
|------|---------|---------|
| Rust | 1.70+ | Core language |
| Cargo | 1.70+ | Package manager |
| Git | 2.30+ | Version control |
| Make | 4.3+ | Build automation |
| Python 3 | 3.10+ | Python plugins |
| Go | 1.21+ | Go plugins |

### 📂 Getting Started

```bash
# 1. Fork the repository on GitHub
# 2. Clone your fork
git clone https://github.com/your-username/imi-core.git
cd imi-core

# 3. Add upstream remote (original repository)
git remote add upstream https://github.com/imi-core/imi-core.git

# 4. Create a feature branch
git checkout -b feature/amazing-feature

# 5. Build the project to verify setup
make build
```

### 🏗️ Building

```bash
# Build debug version
cargo build

# Build release version
make build

# Run tests
make test

# Run all checks
make
```

### 📦 Development Commands

| Command | Description |
|---------|-------------|
| `make build` | Build the imi-core binary |
| `make test` | Run all tests |
| `make clean` | Clean build artifacts |
| `make doctor` | Run doctor on a plugin |
| `make list` | List installed plugins |
| `make help` | Show help |

---

## 🍎 How to Contribute

### 🐛 Reporting Bugs

Before creating bug reports:

1. **Search existing issues** - Check if bug already reported
2. **Use clear title** - e.g., "Plugin doctor check fails on Rust plugins"
3. **Include reproduction steps**:
   - How to trigger the issue
   - Expected behavior
   - Actual behavior
4. **Environment details**:
   - OS and version
   - Rust version (`rustc --version`)
   - imi-core version (`imi-core --version`)
   - Plugin language and version

**Bug Report Template:**
```
## Bug Report: [Title]

### Description
[Clear description of the issue]

### Steps to Reproduce
1. [First step]
2. [Second step]
3. [Third step]

### Expected Behavior
[What should happen]

### Actual Behavior
[What actually happens]

### Environment
- OS: [e.g., Ubuntu 22.04]
- Rust: [e.g., 1.70.0]
- imi-core: [e.g., 0.1.0]
- Plugin: [e.g., web-recon v1.0.0]

### Additional Context
[Any other relevant information]
```

### 🆕 New Features & Enhancements

1. **Discuss first** - Open an issue to discuss the feature idea
2. **Make sure it fits** - Align with project goals
3. **Create implementation plan** - Outline approach
4. **Submit PR** - With working code

**Feature Request Template:**
```
## Feature Request: [Title]

### Problem Motivation
[Why is this needed?]

### Description
[Detailed description of the feature]

### Use Case
[How would you use this?]

### Proposed Solution
[Your idea for implementation]

### Alternatives Considered
[Other approaches you considered]
```

### 📚 Documentation Improvements

We always need better documentation! Contributions include:

- Writing or expanding docs (`docs/` directory)
- Correcting typos or clarifying instructions
- Adding examples or tutorials
- Translating docs to other languages

**Doc contribution tip:** Start with the `docs/PLUGIN_DEV.md` guide and expand from there.

---

## 📝 Coding Standards

### Rust Code Style

Follow standard Rust conventions:

```bash
# Format code
cargo fmt

# Check for errors/warnings
cargo check

# Run clippy (lints)
cargo clippy --all-targets -D warnings
```

#### Naming Conventions

| Item | Convention | Example |
|------|------------|---------|
| Functions | snake_case | `run_plugin()` |
| Types/Structs | PascalCase | `PluginManifest` |
| Variables | snake_case | `plugin_dir` |
| Constants | SCREAMING_SNAKE_CASE | `DEFAULT_TIMEOUT` |
| Modules | snake_case | `plugin_manager` |

#### Documentation Comments

```rust
/// Executes a plugin with the given arguments
///
/// # Arguments
* `target` - The target to analyze
* `flag_format` - Optional regex pattern for flags
* `options` - Additional key=value options

# Returns
* `Ok(())` on success
* `Err(String)` on failure

# Panics
* Never panics (handles errors gracefully)

fn execute_plugin(...) { ... }
```

### Documentation Requirements

All public functions and types must have doc comments:

```rust
/// Plugin manifest structure
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PluginManifest {
    /// Name of the plugin
    pub name: String,
    /// Version of the plugin
    pub version: String,
    /// Category the plugin belongs to
    pub category: String,
    /// Description of plugin functionality
    pub description: String,
    /// Programming language of the plugin
    pub language: String,
    /// Command to build the plugin (optional)
    #[serde(default)]
    pub build_cmd: Option<String>,
    /// Path to executable/script (relative to plugin dir)
    pub entrypoint: String,
    /// Default command-line arguments
    #[serde(default)]
    pub args: Vec<String>,
    /// Command to run doctor check (optional)
    #[serde(default)]
    pub doctor_cmd: Option<String>,
    /// Command to run installer (optional)
    #[serde(default)]
    pub installer_cmd: Option<String>,
}
```

### Error Handling

- Use `Result<T, String>` for functions that can fail
- Provide clear error messages
- Don't panic for expected error conditions

```rust
/// Run a plugin and return output messages
fn run_plugin(...) -> Result<Vec<PluginMessage>, String> {
    // Clear error messages
    Ok(messages)  // Success
    Err("Plugin not found".to_string())  // Clear failure
    Err("Failed to execute: {}".to_string())  // With details
}
```

### Code Organization

- Keep functions small and focused (single responsibility)
- Group related functionality in modules
- Use `pub(crate)` for internal API, `pub` for public API
- Keep module files focused (don't put everything in `lib.rs`)

---

## 🧪 Testing Guidelines

### Test Structure

```rust
#[cfg(test)]
mod tests {
    use imi_core::*;  // or specific imports

    #[test]
    fn test_initialization() {
        let result = imi_core::init();
        assert!(result.is_ok());
    }
    
    #[test]
    fn test_version() {
        assert_eq!(VERSION, "0.1.0");
    }
}
```

### Test Categories

| Test Type | Description | Example |
|-----------|-------------|---------|
| **Unit tests** | Test individual functions | `cargo test --lib` |
| **Integration tests** | Test end-to-end scenarios | `cargo test --all-features` |
| **Doc tests** | Test doc examples | `cargo test --doc` |

### Writing Tests

```rust
/// Test that init() creates required directories
#[test]
fn test_init_creates_directories() {
    // Clean up any previous test state
    let _ = std::fs::remove_dir_all("~/.imi");
    
    // Run init
    let result = imi_core::init();
    
    // Verify success
    assert!(result.is_ok(), "init() should succeed");
    
    // Verify directories exist
    let plugins_dir = dirs::home_dir()
        .map(|h| h.join(".imi").join("plugins"))
        .unwrap_or_default();
    assert!(plugins_dir.exists(), "Plugins directory should be created");
}
```

### Testing Plugins

For plugin execution tests:

```rust
#[test]
fn test_plugin_execution() {
    // Create a temporary plugin directory
    let tmp_dir = std::env::temp_dir().join("imi-test");
    std::fs::create_dir_all(&tmp_dir).unwrap();
    
    // Create minimal plugin structure
    let plugin_dir = tmp_dir.join("test-plugin");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    
    // Create manifest
    let manifest_path = plugin_dir.join("manifest.toml");
    std::fs::write(&manifest_path, r#"
name = "test-plugin"
version = "0.1.0"
category = "triage"
description = "Test plugin"
language = "python"
entrypoint = "run.py"
args = ["target"]
"#).unwrap();
    
    // Create run.py
    let run_py = plugin_dir.join("run.py");
    std::fs::write(&run_py, r#!/usr/bin/env python3
import sys
import json

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    if msg.get("type") == "input":
        print(json.dumps({
            "type": "log",
            "level": "info",
            "msg": f"Analyzing: {msg.get('target', 'unknown')}"
        }))
    elif msg.get("type") == "exit":
        break
"#).unwrap();
    
    # Make executable
    std::fs::setPermissions(&run_py, std::os::unix::fs::PermissionsExt::mode(0o755));
    
    // Run imi-core with the plugin (would need full integration)
    // ...
    
    // Clean up
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
```

### Continuous Integration

The project uses GitHub Actions for testing. See `.github/workflows/` for:

- Rust test suite on multiple platforms
- Documentation builds
- Code quality checks
- Release workflows

Contributions should pass all CI checks before merging.

---

## 📬 Pull Request Process

### Before Submitting PR

1. **Update documentation** if needed (`docs/` directory)
2. **Run all tests** - `make test`
3. **Format code** - `cargo fmt`
4. **Update CHANGELOG.md** - Describe changes
5. **Rebase against upstream** - Keep branch up to date

### Pull Request Template

```markdown
## Description
[What does this PR do?]

## Type of Change
- [ ] Bug fix
- [ ] New feature
- [ ] Documentation update
- [ ] Performance improvement
- [ ] Refactoring
- [ ] Test addition

## Checklist
- [ ] Code follows project style guidelines
- [ ] Tests pass locally
- [ ] Documentation updated
- [ ] No clippy warnings (`cargo clippy --all-targets -D warnings`)
- [ ] CHANGELOG updated
- [ ] Title follows convention (not "Update imi-core")

## Screenshots/GIFs
[If applicable, show before/after]

## Special Notes
[Anything reviewers should know]
```

### Review Process

1. **Author submits PR**
2. **Maintainers review** - Code quality, tests, docs
3. **Address feedback** - Make requested changes
4. **Approval** - Maintainers approve
5. **Merge** - Squash and merge to main

### Review Criteria

- [ ] Code is correct and follows project patterns
- [ ] No regressions introduced
- [ ] Tests cover new functionality
- [ ] Documentation is updated and accurate
- [ ] Commits are well-formed (atomic, descriptive)
- [ ] Branch is up to date with main

---

## 📦 Release Process

### Release Cycle

imi-core follows a regular release cycle:

| Phase | Description |
|-------|-------------|
| **Development** | Active development on `main` branch |
| **Feature freeze** | Freeze new features before release |
| **Beta testing** | Release beta versions for testing |
| **Release candidate** | Final candidate, bug fixes only |
| **General Availability** | Public release |

### Versioning

imi-core uses [Semantic Versioning](https://semver.org/):

```
MAJOR.MINOR.PATCH
```

- **MAJOR**: Breaking API changes
- **MINOR**: New features, backward-compatible
- **PATCH**: Bug fixes, security patches

### Release Checklist

- [ ] All tests pass (`make test`)
- [ ] `cargo build --release` succeeds
- [ ] `cargo clippy --all-targets -D warnings` no warnings
- [ ] Documentation builds successfully
- [ ] CHANGELOG.md updated for version
- [ ] Version tag created: `git tag vMAJOR.MINOR.PATCH`
- [ ] Release notes generated
- [ ] Binary releases uploaded to GitHub
- [ ] Documentation published (if applicable)

### Changelog Format

Follow [Keep a Changelog](https://keepachangelog.com/) format:

```markdown
# CHANGELOG

## [0.2.0] - 2024-01-15
### Added
- New plugin auto-detection feature
- Support for Python 3.11 plugins
- CLI `--format` flag

### Changed
- Improved doctor check performance
- Refactored plugin manager

### Fixed
- Memory leak in plugin execution
- Race condition in concurrent plugin runs

## [0.1.0] - 2024-01-01
### Added
- Initial release
- Core kernel functionality
- Rust, Go, Python plugin support
- Basic CLI commands
```

---

## 📄 License

### imi-core License

This project is licensed under the **MIT License** - see the [LICENSE](LICENSE) file for details.

```
MIT License

Copyright (c) 2024 imi-core Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### Third-Party Licenses

imi-core depends on several open-source packages, each with their own licenses:

| Dependency | License | Notes |
|------------|---------|-------|
| `clap` | MIT / Apache-2.0 | CLI framework |
| `tokio` | MIT | Async runtime |
| `serde` | MIT | Serialization |
| `dirs` | MIT/Apache | System paths |

All third-party license information is available in `Cargo.lock` and can be viewed with:
```bash
cargo license
```

### Contributor License Agreement

By contributing to imi-core, you agree:

1. You own the rights to your contributions or have permissions to submit them
2. Your contributions are submitted under the MIT License
3. Your name/contributions will be attributed in the project
4. You abide by the Code of Conduct

---

## 🙏 Thank You!

Thank you for considering contributing to imi-core! Your help makes this project better for everyone.

- **Questions?** Open an issue or join discussions
- **Need help?** Check the [Wiki](https://github.com/imi-core/imi-core/wiki) or ask in discussions
- **Stay updated** - Watch the repository for release announcements

---

*Contributing guide last updated: November 2024*