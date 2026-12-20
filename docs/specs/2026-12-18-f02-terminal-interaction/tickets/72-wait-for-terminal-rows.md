---
id: f02-terminal-interaction/72
type: task
title: "Wait for the compared terminal rows under load"
status: ready-for-agent
blocked_by: []
covers: []
areas: [tests/terminal-waits]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 72: Wait for the compared terminal rows under load

## Outcome

The terminal lane checks the intended frame even when a redraw takes longer than the quiet window. A missing row or a missed in-window exit still fails.

## Why

Nine replays can sample the previous frame or send a late key under load. ADR 0083 keeps the existing harness. Spec: f02-terminal-interaction Testing decisions, AS2.

## Interfaces

Consumes (exists at this ticket's base):
- The existing `wait_for`, `wait_gone`, `exit_by_ctrl_c_twice` and `Capture::assert_exit_pair` helpers and reader clock tests.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Make the stale-frame failure repeatable by delaying a draw past the test harness’s 150 ms quiet window (ADR 0083). Demonstrate the previous snapshot and the corrected wait. Verify: report the step, expected and observed rows before and after. Withhold the target row as a negative control and show that the wait fails.
- [ ] AC2 In `terminal_composer` wait for the draft and its reflow in `resize_with_a_draft_under_cmd` and the successive edits in `ctrl_underscore_undoes_one_write_at_a_time`. Keep the pauses that separate undo writes. Check the literal Vim cases in `other_editor_modes_type_vim_keys` after their draft changes. Verify: compare every original row and cursor at its intended frame.
- [ ] AC3 Distinguish late Ctrl+C writes from a broken exit in the composer and `terminal_exit::forced_termination_strikes_and_fallback`. Wait for the strike notice or fallback frame before comparing it. Verify: exercise a delayed pair and an in-window pair with the captured input times and exit status. A retry must never hide an in-window failure. Prove the 800 ms boundary at the reader with controlled read times (`chunk-9s2a9ah9.js` `gFo`).
- [ ] AC4 In `terminal_shell` synchronize `notebook_edit_more_prompts_and_rows` with each prompt and result and `ctrl_b_moves_the_running_bash_process_and_exit_stops_it` with running and background state. In `terminal_sessions` wait for the restored mode in `resume_mode_rc_set_plan_saved_accept`. Verify: compare the original rows, tool results, saved mode and process cleanup.
- [ ] AC5 In `terminal_discovery` wait for the matching menu and mention rows after navigation and resizing in `the_menu_and_mention_keys_in_the_default_renderer` and `the_menu_and_mention_list_at_narrow_sizes`. A visible prompt alone cannot signal that the list has settled. Verify: check each existing size, selection and cursor against its fixture.
- [ ] AC6 Show that the waits hold under load. Verify: run each named case repeatedly alone and in the parallel terminal lane. Report passes and attempts per test, any late writes and failed steps. Review the diff for unchanged expected output, timeouts and quiet windows.

## Test seam

Use the pseudo-console lane on conhost (ADR 0001). Keep existing fixtures. Follow `fb2576db` and `escape_pairs_use_the_read_gap` for timing assertions. Exercise delays at the test seam only.

## Scope

Owns: tests/terminal-waits.
Touches shared: the five affected terminal test targets and their common test helpers.
Out of scope: product behaviour, new recordings, blanket sleeps, longer timeouts, weaker comparisons and a different harness.

## Open questions

None.
