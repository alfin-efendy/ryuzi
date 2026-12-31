# test-readiness: what do build and tests need on hosted Linux, macOS and Windows runners, how long, and what fails or cannot run?

## Answer
- Entry points: `tools/test/test.sh` (Linux, and macOS via `make test`, Makefile:30-31) and `tools/test/test.ps1` (Windows). Both default to `cargo test --locked --no-fail-fast`. `make lint` omits `-D warnings` (Makefile:110).
- Latest full runs: macOS 7,366 passed, 0 failed, 13 ignored; Linux 7,416/0/13 (`.agent-work/fix-time-t-warning/evidence/{final-mac,linux}-suite.log`). HEAD's later MCP change (8aec94121) has no full run there.
- Windows: no run found. 81 `apps/cli/tests/*.rs` files are `#![cfg(windows)]`; over 1,100 tests are ignored as "pseudo-console lane", so the default Windows run skips them.
- Intermittent failures exist (below).
- Clippy passes only with warnings (`.agent-work/fix-macos-connect/evidence/final-lint.log`), yet docs/specs/2026-12-17-product-parity/spec.md:490 requires `fmt --check`, `clippy --all-targets -- -D warnings` and `test --locked` for root and each tool package.
- Tests build five packages under `tools/` (conpty-capture, clipboard-stand-in, mock-provider, mcp-peer, spell-peer) on demand with `cargo build --release --locked` (apps/cli/tests/common/tools.rs:11-45), each with its own lock and target. The tools' own tests are outside the workspace (Cargo.toml `exclude`), so `make test` does not run them.

## Details for the spec
| OS | Packages | Env | Command | Last result, duration | Problem tests |
|---|---|---|---|---|---|
| Linux | Rust, clang, libclang-dev, cmake, ninja or make, golang, perl, libssl-dev, binutils (test.sh:2-6). Container also had git, ripgrep, python3, iputils-ping, build-essential, pkg-config (`fix-macos-connect/evidence/linux-prep.log`) | script sets RYUZI_TEST_ROOT=/tmp/ryuzi-test-root, TEMP, TMP, RUSTFLAGS link args (test.sh:24-37) | `./tools/test/test.sh` | 7416/0/13; test execution 800-965 s; warm compile 1-2.5 min. Ubuntu 26.04, non-root | rewind `dialog_clicks::a_row_added_to_the_rewind_choices_moves_no_click` (1 s label); `messaging::a_sub_agents_message_resumes_its_ended_sibling`; `messaging::print_mode_moves_no_running_command_for_a_message` |
| macOS | not recorded; `/bin/zsh` used (terminal_job_control.rs:213); tests set RYUZI_TEST_KEYCHAIN (common/mod.rs:301-307) | same script | `make test` | 7366/0/13; 550-653 s on 18 logical CPUs | stream_json "no stdin data received in 3s" (`a_run_without_a_key…`, `a_401_is_retried…`); the sibling-message test; `errors_before_the_stream_are_retried…` |
| Windows | VS C++ tools, LLVM, CMake (CONTRIBUTING.md) | script sets CMAKE_TOOLCHAIN_FILE, RYUZI_TEST_ROOT (sibling of checkout), TEMP/TMP | `./tools/test/test.ps1` | none | unknown; ignored lane needs the inbox console host |

Also:
- Three `stream_idle` timeouts came from a concurrent `make build` replacing the binary (`fix-macos-install/pr-body.md`/`state.md`): do not share a target directory concurrently.
- Some retry tests always report "running for over 60 seconds".
- `--ignored` wholesale also selects 8 live OpenCode Free tests (network) and long real-time tests.
- Disk: local `target/debug` is 29 GB (`du`; accumulated, not a clean build).
- docs-check needs the checkout and `git ls-files`, no history (tools/docs-check/src/files.rs:16-46). Only `compare-adrs` needs history. build.rs reads only HEAD.
- `tools/implementation-workflow/test` needs an external plugins checkout (`IMPL_PLUGINS_DIR`, default a Windows path; driver.test.mjs:12-16). `tools/highlight-case-f/walk.mjs` has no tests.

## Not found
- Cold build/test duration; any Windows result; any hosted-runner or Ubuntu 24.04 run (not tried).
- Hosted image contents, core counts and free disk: not checked.
- `cargo fmt --check` not run by me (`ci-security-pipeline/notes.md` says clean at a5363aea3). Clippy/test of tool packages: no results found, not tried.
- Whether the macOS keychain tests work on a headless runner: not tried.

## Questions for the user
- Should CI require zero Clippy warnings (spec.md:490), which needs a cleanup first, or start non-blocking?
- Is Windows a required gate now, and should the pseudo-console (`--ignored`) lane run (per PR, scheduled, or not)?
- May CI retry known intermittent tests, or must they be fixed first?
