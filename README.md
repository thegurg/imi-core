# imi-core - Modular Cybersecurity Kernel

[![License: MIT]](https://opensource.org/licenses/MIT)
[![Rust]](https://www.rust-lang.org/)
[![Platform]](https://www.linux.org/)

**imi-core** (Immutable Modular Intelligence Core) is a modular, extensible cybersecurity framework with a Rust kernel and plugins written in multiple languages (Rust, Go, Python).

## 🚀 Quick Start

```bash
# Build the kernel
make build

# List installed plugins
imi-core list

# Install a plugin
imi-core install https://github.com/user/plugin.git

# Run a plugin
imi-core run web/web-recon --target https://example.com

# Doctor check
imi-core doctor web/web-recon

# Auto mode
imi-core auto /path/to/target
```

## 📦 Features

- **Multi-language plugin support** - Rust, Go, Python plugins
- **Plugin isolation** - Each plugin runs in a separate process
- **JSONL protocol** - Standardized communication via stdin/stdout
- **Built-in doctor checks** - Validate plugin health and dependencies
- **Installer support** - Automated plugin installation with build commands
- **Flexible configuration** - Global config + per-plugin overrides
- **Auto-detection** - Intelligent target type detection (URL, ELF, files)
- **Cross-platform** - Works on Linux with Rust

## 📖 Documentation

| Document | Description |
|----------|-------------|
| [`README.md`](README.md) | Overview, installation, quick start |
| [`docs/PLUGIN_DEV.md`](docs/PLUGIN_DEV.md) | Plugin development guide |
| [`docs/API_REF.md`](docs/API_REF.md) | API reference and protocol specification |
| [`docs/CONFIG.md`](docs/CONFIG.md) | Configuration system details |

## 🛠️ Installation

### From Source (Rust)

```bash
# Clone the repository
git clone https://github.com/your-org/imi-core.git
cd imi-core

# Build the kernel
make build

# Run
./target/release/imi-core --help
```

### Via Cargo

```bash
cargo install imi-core
```

## 📋 Requirements

- **Rust** 1.70+ (for building from source)
- **Go** 1.21+ (for Go plugins)
- **Python** 3.10+ (for Python plugins)
- **Git** (for plugin installation)
- **Make** (for Makefile commands)

## 👥 Contributing

We love contributions! Please see the [Contributing Guide](docs/CONTRIBUTING.md) for details.

### Development Workflow

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Make your changes
4. Run tests (`make test`)
5. Commit your changes (`git commit -m 'Add amazing feature'`)
6. Push to the branch (`git push origin feature/amazing-feature`)
7. Open a Pull Request

### Code of Conduct

Please read the [Code of Conduct](docs/CODE_OF_CONDUCT.md) before contributing.

## 📄 License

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

## 📁 Project Structure

```
imi-core/
├── Cargo.toml          # Project dependencies & metadata
├── Makefile            # Build and management commands
├── LICENSE            # MIT License
├── README.md          # Project overview (this file)
├── docs/              # Documentation directory
│   ├── PLUGIN_DEV.md  # Plugin development guide
│   ├── API_REF.md     # API reference
│   └── CONFIG.md      # Configuration details
├── src/               # Rust source code
│   ├── main.rs        # CLI entry point
│   ├── lib.rs         # Library modules
│   ├── protocol.rs    # JSONL protocol definitions
│   ├── manager.rs     # Plugin manager
│   ├── doctor.rs      # Doctor check logic
│   ├── config.rs      # Configuration system
│   └── runner.rs      # Plugin execution
├── plugins/           # Default plugins directory (~/.imi/plugins)
└── target/            # Build artifacts
```

## 🤝 How to Add a New Plugin

1. Create a new directory: `plugins/<category>/<plugin-name>/`
2. Create `manifest.toml` with plugin metadata
3. Create source code in the appropriate language
4. Ensure the plugin follows the JSONL protocol
5. Run `imi-core plugin list` to verify

## 🌐 Community

- **GitHub**: [https://github.com/your-org/imi-core](https://github.com/your-org/imi-core)
- **Issues**: Report bugs and feature requests
- **Discussions**: Ask questions and share ideas

## 🙏 Acknowledgments

- Inspired by [ctf-core](https://github.com/ctf-core) framework
- Built with [Rust](https://www.rust-lang.org/) for safety and performance
- JSONL protocol inspired by [n8n](https://n8n.io/) and other workflow engines

---

*imi-core - Making cybersecurity tools modular and extensible*