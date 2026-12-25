---
id: f02-terminal-interaction/138
type: task
title: "Tests in five terminal targets wait for their frame"
status: ready-for-agent
blocked_by: []
covers: []
areas: [terminal/dialog-test-waits]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 138: Tests in five terminal targets wait for their frame

## Outcome

Eight terminal tests of themes, the command menu, the screen-reader mode, questions and workflows pass on a loaded computer. Each waits for the frame that it compares, and no longer for a quiet screen.

## Why

These tests read the screen after 150 ms without output. On a loaded computer the shell can draw later than that, and the test then compares an older frame. Tickets 110, 124 and 125 repaired the same fault elsewhere. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction Testing decisions.

## Interfaces

Consumes:
- `wait_for`, `wait_gone`, `wait_for_rows`, `wait_for_inverse`, `acting` and `drawn_rows` in `apps/cli/tests/common/shell.rs` (existing).

Produces:
- Any wait that this ticket adds to `apps/cli/tests/common/shell.rs`. (for 139)

## Acceptance criteria

- [ ] AC1 The cause is shown first. Verify: with the shell's draw delayed past the 150 ms window by a temporary change, run each test named below and report the comparison at which it fails. The temporary change is not committed. If a test does not fail this way, the report gives the cause found for it.
- [ ] AC2 In `terminal_theme`, `a_custom_theme_draws_the_frame_in_its_colours` and `a_custom_theme_is_made_saved_and_chosen_from_the_picker` wait for the frame of each recorded step. Verify: both pass with the delay of AC1.
- [ ] AC3 In `terminal_discovery`, `user_and_project_commands_in_the_menu` and `wide_and_emoji_descriptions_in_the_menu` wait for the menu after each key. Verify: both pass with the delay of AC1.
- [ ] AC4 In `terminal_screen_reader`, `the_mode_wins_over_the_other_variables` and `the_review_page_reads_its_answers_and_asks_y_or_n` wait for the line that each key changes. Verify: both pass with the delay of AC1.
- [ ] AC5 `prompt_clicks_on_several_choices` in `terminal_questions` and `a_workflow_call_shows_its_launch_progress_and_completion` in `terminal_workflow` wait for the frame after each key and click. Verify: both pass with the delay of AC1. A click that has to come within a recorded time after the prompt still does.
- [ ] AC6 No expected value changes, no comparison is dropped and no time limit grows to hide a late frame. Verify: the change touches waits only, and the report lists each wait that stays on quiet, with its reason.
- [ ] AC7 This ticket changes the terminal test targets `terminal_theme`, `terminal_discovery`, `terminal_screen_reader`, `terminal_questions` and `terminal_workflow`. `terminal_walkthrough` still passes. Verify: each named test passes ten times alone, and the whole terminal lane passes once. Report both.

## Test seam

The packaged binary on conhost at 120x40 through `apps/cli/tests/common/shell.rs` (ADRs 0001 and 0083). Nothing is recorded and no product code changes.

## Scope

Owns: terminal/dialog-test-waits.
Changes most: the functions that build the steps: `recorded_steps` in `terminal_theme.rs`, `replayed` in `terminal_discovery.rs`, and `base_steps` and `digit_steps` in `terminal_screen_reader.rs`.
Touches shared: `apps/cli/tests/common/prompt_clicks.rs`, and `apps/cli/tests/common/shell.rs` only if a wait is missing there.
Out of scope: the tests of 139, and the 150 ms window itself.

## Hints (may be stale)

Ticket 110 did the same for other tests and shows the way to delay a draw. The fixtures hold the rows after each step, so `drawn_rows` can take them from there.

## Open questions

None.
