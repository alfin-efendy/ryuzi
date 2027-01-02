# Everyday commands for Ryuzi: `make` lists them.
#
# On Windows the build targets enter a Visual Studio developer shell first:
# bindgen (btls-sys through wreq) needs its MSVC headers and a fresh BoringSSL
# configure needs the checked-in CMake toolchain (CONTRIBUTING.md). Tests go
# through tools/test/test.ps1 and tools/test/test.sh, which set up the rest of the
# environment and a test root outside the home directory.

.DEFAULT_GOAL := help

ifeq ($(OS),Windows_NT)
SHELL := cmd.exe
# Found through pwsh: cmd strips the quotes of a command line that starts with
# a quoted path, and vswhere lives under Program Files (x86).
VSWHERE = $(shell pwsh -NoProfile -Command "& (Join-Path $${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe') -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath")
VSDEVCMD = $(VSWHERE)\Common7\Tools\VsDevCmd.bat
# cargo in the developer shell, with the CMake toolchain file set.
CARGO = call "$(VSDEVCMD)" -arch=amd64 -host_arch=amd64 >nul && set "CMAKE_TOOLCHAIN_FILE=$(CURDIR)/tools/cmake/no-asm-toolchain.cmake" && cargo
TEST = pwsh -NoProfile -File tools/test/test.ps1
# Windows does not let cargo replace or delete a ryuzi.exe that runs; the script moves it aside first.
INSTALL = $(CARGO) build --locked --release -p ryuzi && pwsh -NoProfile -File tools/install/install.ps1
UNINSTALL = pwsh -NoProfile -File tools/install/install.ps1 -Uninstall
else
CARGO := cargo
TEST := bash tools/test/test.sh
INSTALL := $(CARGO) install --locked --path apps/cli
UNINSTALL := $(CARGO) uninstall ryuzi
endif

# End-to-end tests are integration tests named apps/cli/tests/e2e_*.rs. None exist yet;
# adding one is enough for `make e2e` to run it.
E2E_TESTS := $(foreach f,$(wildcard apps/cli/tests/e2e_*.rs),--test $(basename $(notdir $(f))))

.PHONY: help build release run install uninstall test e2e fmt lint check clean docs-check docs-index docs-compare-adrs

ifeq ($(firstword $(MAKECMDGOALS)),run)
RUN_ARGS := $(wordlist 2,$(words $(MAKECMDGOALS)),$(MAKECMDGOALS))
# The extra goals are arguments, not targets: a recipe that does nothing keeps make quiet about them.
$(filter-out run,$(sort $(RUN_ARGS))):
	@$(if $(filter Windows_NT,$(OS)),rem,:)
else

help:
	@echo Usage: make TARGET
	@echo Targets:
	@echo   build     Debug build
	@echo   release   Release build
	@echo   run       Run Ryuzi with make run -- --yolo -p hello
	@echo   install   Install ryuzi in the Cargo bin folder
	@echo   uninstall Remove ryuzi from the Cargo bin folder
	@echo   test      Run every test
	@echo   e2e       Run apps/cli/tests/e2e_*.rs
	@echo   fmt       Format the code
	@echo   lint      Run Clippy on every target
	@echo   check     Type-check without linking
	@echo   clean     Remove the build output
	@echo   docs-check Check ledgers, surface lists, paths, ADRs, old ids and index.md
	@echo   docs-index Write index.md in the product-parity folder
	@echo   docs-compare-adrs Compare each ADR with its text at BASE=COMMIT, one-time check of R12
	@echo Variables:
	@echo   ARGS      Arguments for run, test and e2e. Passed before run goals.
	@echo             Use ARGS for quoting, spaces and special characters.

build:
	$(CARGO) build --locked

release:
	$(CARGO) build --locked --release

CARGO_HOME ?= $(if $(filter Windows_NT,$(OS)),$(USERPROFILE),$(HOME))/.cargo

install:
	$(INSTALL)
	@echo Installed ryuzi in "$(CARGO_HOME)/bin" - this folder must be on PATH.

uninstall:
	$(UNINSTALL)

test:
	$(TEST) $(ARGS)

ifeq ($(strip $(E2E_TESTS)),)
e2e:
	@echo No e2e tests yet. Add apps/cli/tests/e2e_NAME.rs and this target runs it.
else
e2e:
	$(TEST) $(E2E_TESTS) $(ARGS)
endif

fmt:
	cargo fmt --all

lint:
	$(CARGO) clippy --locked --all-targets

check:
	$(CARGO) check --locked

clean:
	cargo clean

# Dev-only package tools/docs-check; reads only the repository.
docs-check:
	$(CARGO) run --quiet --locked --manifest-path tools/docs-check/Cargo.toml -- check

docs-index:
	$(CARGO) run --quiet --locked --manifest-path tools/docs-check/Cargo.toml -- index

# One-time comparison of R12; not part of docs-check.
docs-compare-adrs:
	$(if $(BASE),,$(error BASE=<commit> is required))
	$(CARGO) run --quiet --locked --manifest-path tools/docs-check/Cargo.toml -- compare-adrs --base $(BASE)
endif

run:
	$(CARGO) run --locked -- $(ARGS) $(RUN_ARGS)
