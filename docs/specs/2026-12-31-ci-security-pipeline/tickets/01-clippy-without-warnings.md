---
id: ci-security-pipeline/01
type: task
title: "Clippy finds nothing on Linux, macOS and in the Windows code"
status: done
blocked_by: []
covers: [R19]
areas: [clippy-cleanup]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 01: Clippy finds nothing on Linux, macOS and in the Windows code

## Outcome

Clippy with `-D warnings` passes for the root workspace on Linux, on macOS and for the Windows target, and for each package under `tools/`. Ryuzi and its tests behave as before.

## Why

The Clippy jobs of 05 and 07 can only turn green on a tree without warnings. ADR 0011 already asks for this. Spec: ci-security-pipeline R19, Current state, D7.

## Interfaces

Consumes (exists at this ticket's base):
- Rust 1.101.0 with Clippy, the version that the spec pins (existing).
Produces (exact, because 05 and 07 build on it):
- Clippy without warnings on Linux for the root workspace and for each package under `tools/`
- Clippy without warnings for `x86_64-pc-windows-gnu` for the root workspace and for each package under `tools/`
- Clippy without warnings on macOS for the root workspace

## Acceptance criteria

- [ ] AC1 `cargo clippy --all-targets --locked -- -D warnings` exits 0 for the root workspace on macOS and on Linux. Before this ticket it reports about 120 warnings on each. Verify: the command on a Mac and in an Ubuntu 26.04 container, before and after.
- [ ] AC2 The same command with `--target x86_64-pc-windows-gnu` exits 0 for the root workspace. Before this ticket it reports 3 warnings. Verify: the command in an Ubuntu 26.04 container with the packages of the epic, before and after.
- [ ] AC3 The same command exits 0 for `tools/mock-provider`, for both targets. Before this ticket it names one very complex type. Verify: the command, before and after.
- [ ] AC4 An item that no system uses is deleted. An item that only Windows code uses is marked at the item itself, so that a later unused item in the same file is still reported. No file and no crate gets a new general `allow`. Verify: a search of the change for `allow(`, and an unused function added to one of the changed files, which Clippy reports.

## Test seam

No new test: nothing changes in what the program does. The full default lane guards the behaviour, and it runs as many tests as before: 7,443 on macOS and 7,493 on Linux for `2de60b544`.

## Edge cases to pin

- A helper that looks dead on Linux and macOS can still be used by a Windows test. The Windows target has to be checked before it is deleted.
- An import can be unused on one system and needed on another.

## Scope

Owns: clippy-cleanup.
Touches shared: test files and test modules in `apps/cli` and `crates/ryuzi-engine`.
Out of scope: running Clippy in CI (05, 07), new lint rules, and any change of behaviour.

## Hints (may be stale)

On Linux 77 of the 122 warnings are unused functions, 17 are unused imports and 14 are unused constants. All but three of them disappear for the Windows target. Most sit in `apps/cli/tests/tool_loop.rs` (32), `apps/cli/src/adapters/input/tui/tests.rs` (28) and its submodules `yes_no.rs`, `mcp_task_check.rs`, `panel.rs` and `peer_messages.rs` (24), `apps/cli/tests/context.rs` (9) and `apps/cli/tests/sessions.rs` (7).

Three warnings name real code and appear for the Windows target too. Two are a `default` call on a unit struct in `credentials.rs`, and one is a `filter` in `print/concurrency.rs`. macOS and Linux also show a `drop` without effect in `daemon.rs` and a useless conversion in `process.rs`.

`tool_loop.rs` already has an item marked "Windows-only; unused elsewhere", and `daemon.rs` has a `cfg_attr` for the same purpose.

## Open questions

None.
