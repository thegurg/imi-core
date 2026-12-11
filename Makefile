# imi-core Makefile
# Unified modular cybersecurity kernel

CARGO = cargo
BIN = ./target/release/imi-core
MODULES = modules
PROFILES = profiles

.PHONY: all build release clean test check init list scan doctor web tui help

all: build

# Build all workspace crates (debug)
build:
	@echo "=== Building imi-core workspace ==="
	$(CARGO) build
	@echo "Build complete!\n"

# Build release binaries
release:
	@echo "=== Building release binaries ==="
	$(CARGO) build --release
	@echo "Release build complete!\n"

# Check without building
check:
	$(CARGO) check --workspace

# Run all tests
test:
	@echo "=== Running test suite ==="
	$(CARGO) test --workspace
	@echo "Tests complete!\n"

# Clean build artifacts
clean:
	$(CARGO) clean
	@echo "Clean complete!\n"

# Initialize imi-core directories
init: release
	$(BIN) init

# List discovered modules
list: release
	$(BIN) modules list --modules-dir $(MODULES)

# Run a scan with the desktop baseline profile
scan: release
	$(BIN) scan --profile $(PROFILES)/desktop-baseline.toml --modules-dir $(MODULES)

# Doctor check (usage: make doctor MODULE=ssh-audit)
doctor: release
	@if [ -z "$(MODULE)" ]; then \
		echo "Usage: make doctor MODULE=<module-id>"; \
	else \
		$(BIN) doctor $(MODULE) --modules-dir $(MODULES); \
	fi

# Run a single module (usage: make run MODULE=web-recon TARGET=https://example.com)
run: release
	@if [ -z "$(MODULE)" ] || [ -z "$(TARGET)" ]; then \
		echo "Usage: make run MODULE=<id> TARGET=<target>"; \
	else \
		$(BIN) run $(MODULE) --target "$(TARGET)" --modules-dir $(MODULES); \
	fi

# Start the web UI
web: release
	@echo "Web data is bundled next to the binary by build.rs"
	$(CARGO) run --release -p imi-web

# Start the terminal UI
tui: release
	$(CARGO) run --release -p imi-tui -- --modules-dir $(MODULES) \
	  --profile $(PROFILES)/desktop-baseline.toml

# Install a module (usage: make install SOURCE=<path-or-url>)
install: release
	@if [ -z "$(SOURCE)" ]; then \
		echo "Usage: make install SOURCE=<path-or-url>"; \
	else \
		$(BIN) plugin install "$(SOURCE)" --modules-dir $(MODULES); \
	fi

# Create a new module (usage: make new CATEGORY=audit ID=my-module LANG=python)
new: release
	@if [ -z "$(CATEGORY)" ] || [ -z "$(ID)" ] || [ -z "$(LANG)" ]; then \
		echo "Usage: make new CATEGORY=<cat> ID=<id> LANG=<rust|go|python|shell|any>"; \
	else \
		$(BIN) plugin new $(CATEGORY) $(ID) --lang $(LANG) --modules-dir $(MODULES); \
	fi

help:
	@echo "=== imi-core Makefile ==="
	@echo "Targets:"
	@echo "  build       Build workspace (debug)"
	@echo "  release     Build release binaries"
	@echo "  test        Run all tests"
	@echo "  check       cargo check workspace"
	@echo "  clean       Clean build artifacts"
	@echo "  init        Initialize ~/.imi directories"
	@echo "  list        List discovered modules"
	@echo "  scan        Run desktop-baseline scan"
	@echo "  doctor      Doctor a module (set MODULE=)"
	@echo "  run         Run one module (set MODULE= TARGET=)"
	@echo "  web         Start web UI"
	@echo "  tui         Start terminal UI"
	@echo "  install     Install module (set SOURCE=)"
	@echo "  new         Create module skeleton (set CATEGORY= ID= LANG=)"
