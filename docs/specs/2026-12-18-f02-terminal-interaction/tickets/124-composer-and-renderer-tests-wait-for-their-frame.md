---
id: f02-terminal-interaction/124
type: task
title: "Composer and renderer tests wait for the frame they compare"
status: ready-for-agent
blocked_by: []
covers: []
areas: [terminal/composer-test-waits]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 124: Composer and renderer tests wait for the frame they compare

## Outcome

Eight terminal tests of the composer and the default renderer pass on a loaded computer. Each waits for the frame that it compares, and no longer for a quiet screen.

## Why

These tests read the screen after 150 ms without output. On a loaded computer the shell can draw later than that, and the test then compares an older frame. Evidence: the test weaknesses in answer 8 of the spec verdict, and the orchestrator's ruling 10 on them. Spec: f02-terminal-interaction Testing decisions.

## Interfaces

Consumes:
- `wait_for`, `wait_gone`, `wait_for_rows`, `wait_for_inverse` and `drawn_rows` in `apps/cli/tests/common/shell.rs` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 The cause is shown first. Verify: with the shell's draw delayed past the 150 ms window by a temporary change, run each test named in AC2 and AC3 and report the comparison at which it fails. The temporary change is not committed. If a test does not fail this way, the report gives the cause found for it.
- [ ] AC2 In `terminal_composer`, these tests wait for the frame after each key: `a_drag_from_the_draft_leaves_its_cursor_as_recorded`, `altgr_text_follows_the_variable_as_recorded`, `classic_draft_keys_as_recorded`, `history_keys_up_on_a_wrapped_line`, `history_search_panel_keys_as_recorded` and `kill_ctrl_w_prepends`. Verify: each passes with the delay of AC1.
- [ ] AC3 In `terminal_default_renderer`, `esc_pairs_and_the_keys_after_esc` waits for the frame of each key, and `the_tall_draft_scrolls_around_its_middle_row` waits for the row it compares. Verify: each passes with the delay of AC1. The gap between the two presses of Esc stays inside the limit that the test measures.
- [ ] AC4 No expected value changes, no comparison is dropped and no time limit grows to hide a late frame. After a key that changes nothing on the screen, the test waits for something the shell does draw, or a comment says why it waits for quiet. Verify: the change touches waits only, and the report lists each wait that stays on quiet.
- [ ] AC5 This ticket changes the terminal test targets `terminal_composer` and `terminal_default_renderer`. `terminal_walkthrough` still passes. Verify: each named test passes ten times alone, and the whole terminal lane passes once. Report both.

## Test seam

The packaged binary on conhost at 120x40 through `apps/cli/tests/common/shell.rs` (ADRs 0001 and 0083, step B). Nothing is recorded and no product code changes.

## Scope

Owns: terminal/composer-test-waits.
Changes most: `apps/cli/tests/terminal_composer.rs`.
Touches shared: `apps/cli/tests/terminal_default_renderer.rs`, and `apps/cli/tests/common/shell.rs` only if a wait is missing there.
Out of scope: the other late tests (125), and the 150 ms window itself.

## Hints (may be stale)

Ticket 110 did the same for other tests and shows the way to delay a draw.

## Open questions

None.
