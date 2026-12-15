# Everyday commands for Ryuzi: `make` lists them.
#
# On Windows the build targets enter a Visual Studio developer shell first:
# bindgen (btls-sys through wreq) needs its MSVC headers and a fresh BoringSSL
# configure needs the checked-in CMake toolchain (CONTRIBUTING.md). Tests go
# through scripts/test.ps1 and scripts/test.sh, which set up the rest of the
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
TEST = pwsh -NoProfile -File scripts/test.ps1
else
CARGO := cargo
TEST := bash scripts/test.sh
endif

# End-to-end tests are integration tests named tests/e2e_*.rs. None exist yet;
# adding one is enough for `make e2e` to run it.
E2E_TESTS := $(foreach f,$(wildcard tests/e2e_*.rs),--test $(basename $(notdir $(f))))

.PHONY: help build release run test e2e fmt lint check clean

help:
	@echo Usage: make TARGET
	@echo Targets:
	@echo   build     Debug build
	@echo   release   Release build
	@echo   run       Run the shell
	@echo   test      Run every test
	@echo   e2e       Run tests/e2e_*.rs; none exist yet
	@echo   fmt       Format the code
	@echo   lint      Run Clippy on every target
	@echo   check     Type-check without linking
	@echo   clean     Remove the build output
	@echo Variables:
	@echo   ARGS      Extra arguments for run, test and e2e

build:
	$(CARGO) build --locked

release:
	$(CARGO) build --locked --release

run:
	$(CARGO) run --locked -- $(ARGS)

test:
	$(TEST) $(ARGS)

ifeq ($(strip $(E2E_TESTS)),)
e2e:
	@echo No e2e tests yet. Add tests/e2e_NAME.rs and this target runs it.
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
