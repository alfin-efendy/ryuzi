---
id: f02-terminal-interaction/110
type: task
title: "Wait for the compared change in the selection, exit and menu replays"
status: ready-for-agent
blocked_by: []
covers: []
areas: [tests/terminal-change-waits]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 110: Wait for the compared change in the selection, exit and menu replays

## Outcome

These terminal tests compare the frame that their input caused, also on a loaded machine. A missing change still fails.

## Why

`terminal_selection::replay` sends a step without a new notice as a plain action, so a snapshot can come before the redraw. Three other tests wait for a fixed time or for quiet output, and two of them have already failed in a loaded gate. Evidence: polish 11 and section 8 of the second final review. Spec: f02-terminal-interaction Testing decisions, AS2.

## Interfaces

Consumes (exists at this ticket's base):
- `wait_for`, `wait_gone`, `wait_for_rows`, `wait_for_inverse` and `drawn_rows` in `apps/cli/tests/common/shell.rs`, and `waitForInverse` of `tools/conpty-capture` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Show each failure first by delaying a draw past the harness's quiet window of 150 ms (ADR 0083). Verify: report for each of the four tests the step, the rows it expected and the rows it saw before the change, and the pass after it.
- [ ] AC2 In `terminal_selection::replay` every step whose recorded selection, notice or rows differ from the step before waits for that difference. A step with a recorded selection waits for an inverse cell of it, and one that clears the selection waits for that cell to lose it. In the tall `vars-*` cases the wait takes a row that a wheel step cannot move. A step that the recording says changes nothing keeps the quiet window. Verify: all nine `mouse_selection_*` and `mouse_variable*` tests pass, and withholding one recorded selection makes the wait fail.
- [ ] AC3 `terminal_default_renderer::esc_on_a_typed_draft_after_an_armed_exit` waits for the exit hint, the typed draft and the Esc hint where it now sleeps, and reads both windows from the captured output times. It still tells an exit inside the 800 ms window from one after it. Verify: all eight cases pass with the delayed draw of AC1, and a press sent after the window still counts as late.
- [ ] AC4 `terminal_exit::exit_paths_under_cmd` waits for each hint and each cleared draft before it compares them. The pause of more than 5 s before Ctrl+D stays, because the test is about it. Verify: every launch of the test passes with the delayed draw of AC1.
- [ ] AC5 `terminal_discovery::the_command_menu_in_the_fullscreen_renderer` waits for the rows that each key selects, at 120x40 and 80x24. The visible draft alone does not show that the list has moved. Verify: every step compares the rows it compared before, with the delayed draw of AC1.
- [ ] AC6 No expected row, fixture, timeout or quiet window is weakened, and no product file changes. Verify: review the diff, then run each of the four targets ten times alone and once in the parallel lane. Report the passes and the attempts of each named test.
- [ ] AC7 This ticket changes the terminal test targets `terminal_selection`, `terminal_default_renderer`, `terminal_exit` and `terminal_discovery`. `terminal_tool_rows`, `terminal_scrolling` and `terminal_walkthrough`, which use the same helpers, still pass. Verify: run them on conhost and report the results.

## Test seam

The pseudo-console lane on conhost (ADRs 0001 and 0083). Existing fixtures only.

## Scope

Owns: tests/terminal-change-waits.
Changes most: `replay` in `apps/cli/tests/terminal_selection.rs`.
Touches shared: `apps/cli/tests/common/shell.rs`, only if a wait for a cell that loses inverse video is missing.
Out of scope: the Vim replays `vim_ctrl_y_*`, which another change repairs, the custom-theme, wide-description and question-selection tests, longer timeouts, blanket sleeps and product behaviour.

## Open questions

None.
