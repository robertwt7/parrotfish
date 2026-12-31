# Parrotfish. Run `make` to list every target.

YARN ?= corepack yarn
JOBS ?= 6
export JOBS
export PATH := $(HOME)/.cargo/bin:$(PATH)
SYSTEM := $(if $(filter Darwin,$(shell uname -s)),macos,linux)

# llvm-mingw builds the programs for Windows. Any version from 2025 on will do.
LLVM_MINGW ?= $(lastword $(sort $(wildcard $(HOME)/.cache/parrotfish-tools/llvm-mingw-*)))
export LLVM_MINGW

.DEFAULT_GOAL := help
.PHONY: $(shell sed -n 's/^\([a-z0-9-]*\):.*/\1/p' $(firstword $(MAKEFILE_LIST)))

help: ## Show this help
	@awk 'BEGIN { FS = ":.*## " } \
		/^## -+ .* -+$$/ { gsub(/^## -+ | -+$$/, ""); printf "\n\033[1m%s\033[0m\n", $$0; next } \
		/^[a-z0-9-]+:.*## / { printf "  \033[36m%-16s\033[0m %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

## ---- Try it ----

setup: ## First time: install packages
	$(YARN) install

window: ## The window in a browser, with a pretend Rust side, on http://localhost:5190
	$(YARN) dev

engines: ## Build ffmpeg, whisper.cpp and llama.cpp for this computer. Takes a few minutes
	engines/build.sh $(SYSTEM)

## ---- Checks ----

check: check-types format-check lint test check-window ## Everything to run before a commit

test: ## Tests of the Rust side. Those of real sound need `make engines` first
	cargo test -p parrotfish-core $(ARGS)

lint: ## Clippy, for this computer
	cargo clippy -p parrotfish-core --all-targets -- -D warnings

lint-windows: ## Clippy for the whole app, as Windows sees it. Needs `make installer` once
	PATH="$(LLVM_MINGW)/bin:$$PATH" cargo clippy --workspace --target x86_64-pc-windows-gnullvm -- -D warnings

check-types: ## Type-check the window
	$(YARN) tsc

check-window: ## Walk through the window at three sizes. Pictures go to dist/pictures (ARGS=small)
	node tools/window.mjs $(ARGS)

format: ## Format every file
	cargo fmt --all
	$(YARN) prettier --write .

format-check: ## Fail if a file is not formatted
	cargo fmt --all --check
	$(YARN) prettier --check .

## ---- Build ----

icons: ## Draw every icon again from brand/
	node tools/icons.mjs

engines-windows: ## Build the engines for Windows, on Linux
	engines/build.sh windows

installer: ## The Windows installer, on Linux: dist/Parrotfish-windows.exe
	tools/windows.sh

mac: ## The Mac app, on a Mac: dist/Parrotfish-mac.dmg
	tools/mac.sh

## ---- Release (yours to run: this publishes) ----

release: ## Check, tag and push a version (VERSION=0.1.0). GitHub then builds it and makes the release
	@tools/release.sh "$(VERSION)"
