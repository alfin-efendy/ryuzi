---
id: f02-terminal-interaction/122
type: task
title: "Dialogs record their option cells while they draw"
status: ready-for-agent
blocked_by: [121]
covers: []
areas: [dialogs/option-cells]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 122: Dialogs record their option cells while they draw

## Outcome

Every dialog that takes clicks records the cells of an option when it draws that option. A new row in a dialog can no longer move a click to another option. The screens and the clicks stay the same.

## Why

Several dialogs work out an option's row afterwards by counting from the first or last drawn row. If somebody adds a footer row, the count is wrong and a click chooses another option, without a compile error. In the exit dialog that could stop running tasks. Ticket 107 already records the cells while drawing for its prompts. Evidence: polish 6 of the standards verdict in the third final review. Spec: f02-terminal-interaction Testing decisions.

## Interfaces

Consumes:
- Both dialogs choose an option by its index, from a digit, Enter or a click. (from 121)
- `Options` in `option_clicks.rs`, and the prompts and the Model picker that fill it while they draw (existing).

Produces:
- Every dialog with clickable options fills `Options` while it draws. (for 123)

## Acceptance criteria

- [ ] AC1 The exit dialog (`background_exit.rs`), the fullscreen offer (`fullscreen_offer.rs`), the switch dialog (`conversation/clicks.rs`), the two dialogs in `permissions.rs`, the choices in `rewind.rs` and the theme picker fill `Options` while they draw. Verify: a search finds no code in these files that works out an option's row from the length of the drawn rows.
- [ ] AC2 Every cell that chooses an option today still chooses the same one, and no other cell does. Verify: before the change, a test writes the option under every cell of each dialog at 120x40 and 80x24. Compare the list after the change.
- [ ] AC3 A row added above or below the options keeps the clicks right. Verify: for each dialog, a unit test draws it with one more footer row and clicks each option.
- [ ] AC4 The dialogs look as before in both renderers and in screen-reader mode. Verify: their frame tests pass unchanged.
- [ ] AC5 No terminal test target changes. `terminal_questions`, `terminal_renderer`, `terminal_default_renderer`, `terminal_sessions`, `terminal_monitor`, `terminal_theme`, `terminal_model`, `terminal_exit`, `terminal_selection`, `terminal_screen_reader` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.

## Test seam

The existing adapter tests of each dialog, run before and after, and the terminal tests on conhost at 120x40 (ADRs 0001 and 0083). Nothing is recorded, because no behaviour changes.

## Scope

Owns: dialogs/option-cells.
Changes most: the drawing of `background_exit.rs` and `fullscreen_offer.rs`.
Touches shared: `conversation/clicks.rs`, `permissions.rs`, `rewind.rs` and the theme picker.
Out of scope: which dialogs take clicks, and any new key.

## Hints (may be stale)

The rows are counted at `background_exit.rs:56`, `fullscreen_offer.rs:38`, `permissions.rs:493` and `permissions.rs:1206`, in `choice_cells` of `rewind.rs`, and in `conversation/clicks.rs` with `len() - 4`. The Model picker shows the pattern to follow: `rows_in` takes the options to fill.

## Open questions

None.
