# Contributing to Ryuzi

Use English for repository content and filenames.

Use project-owned fixtures and assets. Keep reference binaries, machine-specific paths, and raw captures out of version control. Preserve required third-party license notices.

## Building and testing

Use `make run -- --yolo -p hello` for simple arguments. `ARGS` comes first and supports shell quoting, as in `make run ARGS='-p "hello world"'`. Use it with appropriate escaping for `=`, `$` and `#`.
`make install` installs the release binary in Cargo's bin folder (keep it on PATH). `make uninstall` removes it.

Run `./tools/test/test.ps1` on Windows or `./tools/test/test.sh` on Linux (extra arguments go to `cargo test`). Both set the environment a build needs; do not build from a plain shell on Windows.

- Windows: the script finds Visual Studio with `vswhere` and enters its developer shell — bindgen (btls-sys, through wreq) needs the MSVC header paths only that shell sets — and points CMake at `tools/cmake/no-asm-toolchain.cmake`. A fresh BoringSSL configure otherwise fails with CMake 4.x whether nasm is present (it rejects `CMAKE_MSVC_RUNTIME_LIBRARY` for the ASM_NASM language) or absent (`enable_language(ASM_NASM)` finds no compiler). LLVM (for libclang) and CMake must be installed.
- Linux: needs clang/libclang, CMake, Ninja or Make, Go, Perl, libssl-dev and binutils (`nm`/`objcopy`, for btls-sys's symbol prefixing; see the target-specific `wreq` features in `Cargo.toml`); the script picks up a user-local LLVM under `~/local/llvm18` when present.

The suite refuses a test root inside the home directory, at a drive root, or below a folder holding a workspace marker; the scripts default `RYUZI_TEST_ROOT`, `TEMP` and `TMP` outside the home directory. Set `RYUZI_TEST_ROOT` to override. The unit tests get a scratch home folder of the test process, so no unit test reads or writes the home or the profile of the person who runs them; a test that needs something there puts it there (`src/adapters/output/profile.rs`, `test_home`).

## Where things live

The module comments under `src/` give the boundaries. [ADR 0057](docs/adr/0057-send-web-search-to-a-named-search-service-for-every-model.md) shows how they work for web search.

- `src/domain/` holds decisions and the data they use. Keep terminal, network and file I/O out.
- `src/application/` orders the work and defines the ports it needs. Leave the concrete I/O to adapters.
- `src/adapters/` connects the application to the outside world. Keep policy decisions in the domain.
- `src/adapters/input/` turns commands and keystrokes into requests and presents replies. Leave Provider I/O to output adapters.
- `src/adapters/output/` talks to Providers, files and other processes. Keep screen drawing out.

Follow an existing example when adding something.

- For a subcommand, parse it in `src/adapters/input/cli.rs`, dispatch it in `src/main.rs` and follow `src/adapters/input/cli/doctor.rs` for the command itself.
- For a tool, add its entry in `src/application/tools.rs` and follow `src/application/tools/web_search.rs` for its arguments and result.
- For a Provider, put the adapter in `src/adapters/output/`. Implement the port defined in `src/application/chat.rs`, as the test Provider in `src/adapters/output/recording.rs` does. Wire the new Provider into `src/main.rs`. A Provider's wire identity is changed in that Provider's `identity.rs`, and the golden tests and the guard test `wire_identity_stays_home` say when a request changed.
- For a shell screen, follow `src/adapters/input/tui/help.rs`. Write each new sentence a person sees in full in the file that draws the screen. Never assemble it from fragments across files.
- Put unit tests beside the code and tests that run the program in `tests/`, as in `tests/cli_doctor.rs`. The recordings of the comparator's behavior live in `fixtures/`.

`docs/adr/` records decisions, `docs/plans/` describes the product and its delivery, and `docs/agents/` explains the local ticket and documentation conventions. `tools/` holds the test programs and build helpers, including the scripts in `tools/test/`.

[ADR 0063](docs/adr/0063-open-a-session-and-drive-a-turn-in-one-engine.md) moves the terminal program and engine into separate crates. Update this section with that move.
