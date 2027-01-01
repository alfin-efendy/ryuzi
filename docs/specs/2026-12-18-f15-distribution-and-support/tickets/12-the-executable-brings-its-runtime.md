---
id: f15-distribution-and-support/12
type: task
title: "The executable needs no DLL that Windows does not bring"
status: ready-for-agent
blocked_by: []
covers: [R13]
areas: [distribution/runtime]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: The executable needs no DLL that Windows does not bring

## Outcome

`ryuzi.exe` starts on a Windows that has no Visual C++ runtime, because that runtime is linked into it. Demo path: build the release, list the DLLs that it imports, and find Windows's own alone.

## Why

The first release is one file that a person copies, without an installer (product-parity/D13). The release executable of 2027-01-01 imports `MSVCP140.dll` and `VCRUNTIME140.dll`. Windows does not bring them: they come with the Visual C++ runtime, which other programs install. On a PC without it `ryuzi.exe` does not start at all: Windows ends it with the status 0xC0000135, a DLL that was not found. No test can see it, because every computer that builds Ryuzi has the runtime, and so has GitHub's runner. Spec: f15-distribution-and-support R13.

The setting stands in two places. Rust links the runtime as a DLL by default, and `tools/cmake/no-asm-toolchain.cmake` sets `CMAKE_MSVC_RUNTIME_LIBRARY` to `MultiThreadedDLL` for BoringSSL, so that it fits Rust's default.

## Interfaces

Consumes (exists at this ticket's base):
- The build of the executable: `make build`, `make release` and `tools/test/test.ps1` (existing).

Produces (exact, because 06 builds on it):
- `the list of the DLLs that the executable may import`, in a test of `apps/cli/tests/`

## Acceptance criteria

- [ ] AC1 Given the executable that the tests build, when its import table is read, then every DLL in it stands on the list that the test holds, and `MSVCP140.dll`, `VCRUNTIME140.dll` and `VCRUNTIME140_1.dll` are not among them. The list names only what every Windows 10 and 11 brings, as `KERNEL32.dll`, `ntdll.dll`, `ADVAPI32.dll`, `bcrypt.dll`, `crypt32.dll`, `WS2_32.dll` and the sets `api-ms-win-core-*` and `api-ms-win-crt-*`. Verify: a test on Windows that fails before the change, and `dumpbin /dependents` on the release executable in the pull request.
- [ ] AC2 Given a DLL that the list does not hold, then the test fails and names it, and its message says that a new name needs a reason. Verify: run the test with one name taken out of the list.
- [ ] AC3 Given the changed build, when `make build`, `make release` and `tools/test/test.ps1` run on Windows, then each ends as before, and a debug build links no second runtime. Verify: the three commands, with the end of their output in the pull request.
- [ ] AC4 The test is part of the default lane on Windows, so the Windows suite of CI runs it. The Linux and macOS builds and the check of the Windows code on Linux do not change. Verify: CI Gate is green, and a Windows suite that a person starts runs the test.
- [ ] AC5 The gap of R13 in `ledger.md` no longer names the runtime, and the row names the test. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

The built executable as a file: a test reads its import table. No seam of the root spec starts a program on a Windows without the runtime.

## Edge cases to pin

- A DLL that Ryuzi loads while it runs stands in no import table. The pull request lists each such name in Ryuzi's own code, or says that there is none.
- The `gnu` target, which CI checks on Linux, has another runtime. The setting holds for the `msvc` target alone.

## Scope

Owns: distribution/runtime.
Touches shared: `tools/cmake/no-asm-toolchain.cmake` and Cargo's settings for the `msvc` target.
Out of scope: the run on a clean Windows (06), an installer (R14), and signing the executable.

## Hints (may be stale)

- Rust's switch is `-C target-feature=+crt-static`, in a Cargo configuration for `x86_64-pc-windows-msvc`. The CMake name for the same runtime is `MultiThreaded`.
- The import table is the second data directory of the PE header. Reading the DLL names takes a few dozen lines and no new crate.

## Open questions

None.
