# Contributing to Ryuzi

Use English for repository content and filenames.

Use project-owned fixtures and assets. Keep reference binaries, machine-specific paths, and raw captures out of version control. Preserve required third-party license notices.

## Building and testing

Use `make run -- --yolo -p hello` for simple arguments. `ARGS` comes first and supports shell quoting, as in `make run ARGS='-p "hello world"'`. Use it with appropriate escaping for `=`, `$` and `#`.
`make install` installs the release binary in Cargo's bin folder (keep it on PATH). `make uninstall` removes it.

Run `./tools/test/test.ps1` on Windows or `./tools/test/test.sh` on Linux (extra arguments go to `cargo test`). Both set the environment a build needs; do not build from a plain shell on Windows.

- Windows: the script finds Visual Studio with `vswhere` and enters its developer shell — bindgen (btls-sys, through wreq) needs the MSVC header paths only that shell sets — and points CMake at `tools/cmake/no-asm-toolchain.cmake`. A fresh BoringSSL configure otherwise fails with CMake 4.x whether nasm is present (it rejects `CMAKE_MSVC_RUNTIME_LIBRARY` for the ASM_NASM language) or absent (`enable_language(ASM_NASM)` finds no compiler). LLVM (for libclang) and CMake must be installed.
- Linux: needs clang/libclang, CMake, Ninja or Make, Go, Perl, libssl-dev and binutils (`nm`/`objcopy`, for btls-sys's symbol prefixing; see the target-specific `wreq` features in `Cargo.toml`); the script picks up a user-local LLVM under `~/local/llvm18` when present.

The suite refuses a test root inside the home directory, at a drive root, or below a folder holding a workspace marker; the scripts default `RYUZI_TEST_ROOT`, `TEMP` and `TMP` outside the home directory. Set `RYUZI_TEST_ROOT` to override.
