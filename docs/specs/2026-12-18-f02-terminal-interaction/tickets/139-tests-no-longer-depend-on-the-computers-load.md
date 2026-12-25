---
id: f02-terminal-interaction/139
type: task
title: "More tests no longer depend on the computer's load"
status: ready-for-agent
blocked_by: [138]
covers: []
areas: [test-support/load]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 139: More tests no longer depend on the computer's load

## Outcome

Tests that fail now and then on a loaded computer, for reasons other than a late frame, pass there. A failure in them again means a defect in the product.

## Why

These failures cost a repeated gate each time and hide real defects. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction Testing decisions.

## Interfaces

Consumes:
- Any wait that 138 adds to `apps/cli/tests/common/shell.rs`. (from 138)

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 The cause of each failure is shown first, with processes that keep every processor busy. Verify: the report names for each test below the comparison or wait that failed and why. When the cause is a defect of the product, the test stays as it is, and the report names the defect and the function.
- [ ] AC2 `mouse_selection_copy_on_select_false` in `terminal_selection` measures how long the notice stays from the time the shell drew it, not from the time the test sent the input. The allowed difference does not grow. Verify: it passes under the load of AC1, and fails when the notice stays one second longer.
- [ ] AC3 `mcp_deadline_without_poll` in `mcp/stdio.rs` reads the pid of the stalled server only after the server wrote it. Verify: it passes with a server that starts one second late, and still shows that the deadline ends the server without a poll.
- [ ] AC4 `resume_mode_rp_default_saved_plan` in `terminal_sessions` and `an_explicit_inbox_path_is_bound_and_a_busy_or_invalid_one_refused` in `background` pass under the load of AC1. Verify: each passes ten times. When a failure cannot be reproduced in fifty runs under load, the report says so, and the test prints the screen and the wait that failed.
- [ ] AC5 Test processes that run at the same time build the helper programs `mock-provider`, `mcp-peer` and `spell-peer` and the programs of `common/shell.rs` one after another. No process replaces a program that another one runs. Verify: twelve test processes that start together after the sources changed all pass their first use of a helper.
- [ ] AC6 `conpty-capture` tries a loopback post again within its limit of five seconds when Windows has no socket buffer left (os error 10055), and only then. Verify: a unit test of the function with an injected error, and `ordinary_bash_calls_are_read_one_by_one` in `terminal_screen_reader` passes ten times.
- [ ] AC7 This ticket changes the terminal test target `terminal_selection`, the helpers of all terminal targets and the harness. `terminal_sessions`, `terminal_screen_reader`, `terminal_questions` and `terminal_walkthrough` still pass. Verify: the whole terminal lane passes once. Report the results.

## Test seam

The existing tests on conhost through `apps/cli/tests/common/` (ADRs 0001 and 0083), and the engine's unit tests. Nothing is recorded and no product code changes.

## Scope

Owns: test-support/load.
Changes most: `binary` in `apps/cli/tests/common/mock.rs`, and the same functions of `mcp_peer.rs`, `spell_peer.rs` and `shell.rs`.
Touches shared: `replay` in `apps/cli/tests/terminal_selection.rs`, `mcp/stdio.rs` in its tests only, and `post_loopback` in `tools/conpty-capture/src/main.rs`.
Out of scope: tests that read a frame too early (138), and `cli_root.rs`, which builds a program of its own.

## Hints (may be stale)

The notice's time is compared at about line 894 of `terminal_selection.rs`: it showed for 3109 ms, and 2900 ms were allowed. The build race left `Access is denied` while cargo removed `mock-provider.exe`. The wait of `resume_mode_rp_default_saved_plan` timed out after about 20 s, in `check_resume_mode`. In `mcp/stdio.rs` the pid is read by `pid` after a deadline of 2 s.

## Open questions

None.
