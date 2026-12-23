---
id: f02-terminal-interaction/125
type: task
title: "Scrolling, selection and tool row tests wait for their frame"
status: ready-for-agent
blocked_by: [123]
covers: []
areas: [terminal/tool-row-test-waits]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 125: Scrolling, selection and tool row tests wait for their frame

## Outcome

Five terminal tests of scrolling, selection and tool rows pass on a loaded computer and in a test folder with a path of any length.

## Why

Some of these tests read the screen before the shell drew the frame they compare. The wheel test measures time on the test's side, and one test's row depends on the length of the test folder's path. Evidence: the test weaknesses in answer 8 of the spec verdict, and the orchestrator's ruling 10 on them. Spec: f02-terminal-interaction Testing decisions.

## Interfaces

Consumes:
- One builder for SGR mouse reports in `apps/cli/tests/common/`. (from 123)
- `wait_for`, `wait_gone`, `wait_for_rows`, `wait_for_inverse` and `drawn_rows` in `apps/cli/tests/common/shell.rs` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 The cause is shown first. Verify: with the shell's draw delayed past the 150 ms window by a temporary change, run each test named below and report the comparison at which it fails. The temporary change is not committed. If a test does not fail this way, the report gives the cause found for it.
- [ ] AC2 `wheel_speed_follows_the_variable_and_the_acceleration_setting` in `terminal_scrolling` works out the expected rows from the times at which the shell read the wheel reports, not from the times at which the test sent them. The allowed difference stays the same. Verify: the test passes with a pause added between two sends, and still fails when the acceleration is switched off in the shell.
- [ ] AC3 `mouse_selection_writes_at_release_before_any_copy_key` in `terminal_selection` waits for the highlight before the release and for the copy after it. Verify: it passes with the delay of AC1, and still fails when the copy happens only at a key.
- [ ] AC4 `large_patch_opens_and_closes` and `searches_collapse_to_their_group_in_every_mode` in `terminal_tool_rows` wait for the rows they compare. Verify: both pass with the delay of AC1.
- [ ] AC5 `missing_read_opens_as_a_group` in `terminal_tool_rows` compares a row that does not depend on the length of the test folder's path. Verify: it passes with a short and with a long `RYUZI_TEST_ROOT`.
- [ ] AC6 `searches_collapse_to_their_group_in_every_mode` also compares the rows of a Read, an Edit and a Write under `--yolo`, which it does not do today. Verify: the test has these comparisons, with rows from a recorded fixture.
- [ ] AC7 No expected value changes, no comparison is dropped and no time limit grows to hide a late frame. Verify: the report lists each wait that stays on quiet, with its reason.
- [ ] AC8 This ticket changes the terminal test targets `terminal_scrolling`, `terminal_selection` and `terminal_tool_rows`. `terminal_walkthrough` still passes. Verify: each named test passes ten times alone, and the whole terminal lane passes once. Report both.

## Test seam

The packaged binary on conhost at 120x40 through `apps/cli/tests/common/shell.rs` (ADRs 0001 and 0083, step B). Nothing is recorded and no product code changes.

## Scope

Owns: terminal/tool-row-test-waits.
Changes most: `apps/cli/tests/terminal_tool_rows.rs`.
Touches shared: `apps/cli/tests/terminal_scrolling.rs`, `apps/cli/tests/terminal_selection.rs`, and `apps/cli/tests/common/shell.rs` if a wait is missing there.
Out of scope: the composer and renderer tests (124), and the 150 ms window itself.

## Hints (may be stale)

Ticket 110 did the same for other tests and shows the way to delay a draw. `large_patch_opens_and_closes` and `missing_read_opens_as_a_group` are in the module `result_kinds`.

## Open questions

None.
