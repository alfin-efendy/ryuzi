---
id: f02-terminal-interaction/104
type: task
title: "Move the link opener beside the engine's browser opener"
status: ready-for-agent
blocked_by: []
covers: []
areas: [engine/link-opener]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 104: Move the link opener beside the engine's browser opener

## Outcome

The program that opens a clicked link starts from the folder that talks to other processes. A test can switch it off, and a start that fails is found in the debug log. What a click opens stays the same.

## Why

`opener.rs` in the terminal adapter starts `explorer`, `rundll32`, `open` and `xdg-open`. `CONTRIBUTING.md`, "Where things live", gives other processes to `crates/ryuzi-engine/src/adapters/output/`. The opener ignores `RYUZI_NO_BROWSER` and drops a failed start. Evidence: gap 1 of the second standards review. 106 needs the guard for its terminal test. Spec: f02-terminal-interaction Testing decisions.

## Interfaces

Consumes (exists at this ticket's base):
- `loopback::browser` and its guard `print_instead_of_browser` in `crates/ryuzi-engine/src/adapters/output/loopback.rs`, and the silent check in `interactive_login` in `enrollment.rs` (existing).
- `Links::default` in `reply_links.rs`, which holds the opener as a closure (existing).

Produces (exact, because 106 builds on it):
- With `RYUZI_NO_BROWSER` set, the link opener starts no program and writes nothing to the terminal.

## Acceptance criteria

- [ ] AC1 The opener and its tests live in a module of `crates/ryuzi-engine/src/adapters/output/`, and no file under `apps/cli/src/adapters/input/` starts a program to open a link. Verify: a search for `rundll32`, `explorer` and `xdg-open` under `apps/cli/src/adapters/input/` finds no start of a program, and `reply_links_reveal_local_paths_and_dispatch_allowed_urls_only` passes at its new place.
- [ ] AC2 One function reads `RYUZI_NO_BROWSER` for the browser sign-in, the sign-in panel and the link opener. The browser sign-in still prints its URL, and the sign-in panel still prints nothing. Given the variable and a link, then no program starts and nothing is printed, because a printed line would draw over the shell's screen. Verify: a unit test of the opener with the variable set, and the `RYUZI_NO_BROWSER` cases of `provider_accounts` unchanged.
- [ ] AC3 Given a target whose program cannot be started, then the debug log gets one warning that names the program and the error, and the shell goes on. A refused target starts nothing and is not logged as a failed start. Verify: a test with a program that does not exist, and one with `javascript:alert(1)`.
- [ ] AC4 The targets and arguments do not change. Verify: compare the program and its arguments for a `file:///` URL and an `https://` URL before and after the move.
- [ ] AC5 No terminal test target changes. `terminal_reply_links`, `terminal_selection`, `terminal_tool_rows` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results. Correct the path of `opener.rs` in the proofs of R80, run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Unit tests of the module with the command it would run, without starting it. The adapter tests keep their stand-in closure in `Links`.

## Scope

Owns: engine/link-opener.
Changes most: `opener.rs`, which moves.
Touches shared: `loopback.rs`, `enrollment.rs` at `interactive_login`, and `Links::default` in `reply_links.rs`.
Out of scope: which click opens a link (106), new URL schemes, and the browser of the reference's `BROWSER` variable.

## Hints (may be stale)

The debug log of the shell is `debug::log` in `apps/cli/src/adapters/input/debug.rs`. The engine does not know it, so the opener returns the failure and the caller logs it.

## Open questions

None.
