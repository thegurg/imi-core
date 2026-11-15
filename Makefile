.PHONY: all build clean test doctor plugin-install plugin-remove plugin-list help

all: build

build:
	@echo "=== Building imi-core kernel ==="
	cargo build --release
	@echo "Build complete!\n"

clean:
	@echo "=== Cleaning build artifacts ==="
	cargo clean
	@echo "Clean complete!\n"

test:
	@echo "=== Running tests ==="
	cargo test
	@echo "Tests complete!\n"

run: build
	@echo "=== Running imi-core ==="
	./target/release/imi-core

doctor:
	@echo "=== Running doctor check ==="
	@if [ -z "$(CATEGORY)" ] || [ -z "$(PLUGIN)" ]; then \
		echo "Usage: make doctor CATEGORY=<category> PLUGIN=<plugin_name>"; \
	else \
		./target/release/imi-core doctor $(CATEGORY)/$(PLUGIN); \
	fi

list:
	@echo "=== Listing plugins ==="
	./target/release/imi-core list

plugin-install:
	@if [ -z "$(GIT_URL)" ]; then \
		echo "Error: GIT_URL not set"; \
		echo "Usage: make plugin-install GIT_URL=https://github.com/user/plugin.git"; \
	else \
		echo "Installing plugin from $(GIT_URL)..."; \
		./target/release/imi-core install $(GIT_URL); \
	fi

plugin-remove:
	@if [ -z "$(PLUGIN)" ]; then \
		echo "Error: PLUGIN not set"; \
		echo "Usage: make plugin-remove PLUGIN=web/web-recon"; \
	else \
		./target/release/imi-core remove $(PLUGIN); \
	fi

help:
	@echo "=== IMI Core Makefile Help ==="
	@echo "Targets:"
	@echo "  build           Build the imi-core kernel"
	@echo "  clean           Clean build artifacts"
	@echo "  test            Run tests"
	@echo "  run             Run the kernel"
	@echo "  doctor          Run doctor check on plugin"
	@echo "  list            List installed plugins"
	@echo "  plugin-install  Install plugin (set GIT_URL variable)"
	@echo "  plugin-remove   Remove plugin (set PLUGIN variable)"
	@echo ""
	@echo "Examples:"
	@echo "  make build"
	@echo "  make doctor CATEGORY=web PLUGIN=web-recon"
	@echo "  make plugin-install GIT_URL=https://github.com/user/plugin.git"
