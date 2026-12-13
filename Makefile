.PHONY: dev dev-trace dev-all run tui tui-dev check clippy test fmt fixture fixture-check help

DEV_LOG := commander_tournament=debug,commander_tournament_core=debug
TRACE_LOG := commander_tournament=trace,commander_tournament_core=trace
TUI_DEV_LOG := commander_tournament_tui=debug,commander_tournament_core=debug

dev: ## Run the app with debug logging for workspace crates
	RUST_LOG=$(DEV_LOG) cargo run

dev-trace: ## Run the app with trace logging for workspace crates
	RUST_LOG=$(TRACE_LOG) cargo run

dev-all: ## Run the app with debug logging for all crates (including dependencies)
	RUST_LOG=debug cargo run

run: ## Run the app without extra RUST_LOG overrides
	cargo run

tui: ## Run the TUI application
	cargo run -p commander_tournament_tui

tui-dev: ## Run the TUI application with debug logging to tui.log
	COMMANDER_TUI_LOG=tui.log RUST_LOG=$(TUI_DEV_LOG) cargo run -p commander_tournament_tui

check: ## Check all workspace targets
	cargo check --workspace --all-targets

clippy: ## Run clippy across all workspace targets
	cargo clippy --workspace --all-targets

test: ## Run all workspace tests
	cargo test --workspace

fmt: ## Format all workspace crates
	cargo fmt --all

fixture: ## Generate or update the compatibility fixture for the current schema
	cargo run -p commander_tournament_core --example create_current_fixture

fixture-check: ## Verify compatibility fixtures are up to date
	cargo run -p commander_tournament_core --example create_current_fixture -- --check

help: ## Show available make targets
	@grep -E '^[a-zA-Z0-9_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}'
