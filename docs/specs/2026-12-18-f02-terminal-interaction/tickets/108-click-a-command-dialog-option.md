---
id: f02-terminal-interaction/108
type: story
title: "Choose an option of a command's dialog with a click"
status: ready-for-agent
blocked_by: [107]
covers: [R22]
areas: [screen/dialog-option-clicks]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 108: Choose an option of a command's dialog with a click

## Outcome

A click on an option of a dialog that a command opens chooses it as its number key does. Demo path: run `/theme` and click `Light mode`. Then run `/model` and click a Model.

## Why

The reference draws these dialogs with the same option list as its prompts, and a click chooses there too. Evidence: finding 7 of the second final review. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes (exists at this ticket's base):
- An open panel can say which of its options a screen cell belongs to, and `Shell::mouse` gives a click on that cell to the panel as the choice of that option. (from 107)
- The dialogs that take number keys: the theme picker (`theme.rs`), the Model picker (`model_picker.rs`) and its confirmation, `/add-dir` and the destination of a new rule (`permissions.rs`), the exit with background work (`background_exit.rs`), the choices of `/rewind` (`rewind.rs`) and the fullscreen offer (`fullscreen_offer.rs`) (existing).
- Their key recordings: `tests/fixtures/terminal/theme-picker-120x40.json`, `tests/fixtures/selection/model-picker-digit-choices-120x40.json`, `tests/fixtures/selection/model-switch-confirmation-keys-120x40.json`, `tests/fixtures/settings/add-dir-confirm-digits-120x40.json`, `tests/fixtures/settings/permissions-destination-digits-120x40.json`, `tests/fixtures/authorization/exit-dialog-digits-120x40.json` and `tests/fixtures/sessions/rewind-summarize-digits-120x40.json` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `dialog-option-clicks-120x40.json` in `tests/fixtures/terminal/` first. In each dialog named under Interfaces, click an option that has no focus and, in a fresh launch, the one that has it. In the theme picker also click `New custom theme…` and the current theme, and in the Model picker the effort row and the row that says how many Models are above or below. The fullscreen offer is drawn in classic, where the reference may take no click. Verify: the fixture gives the rows after each click, the settings file and the requests, with build 2.1.337, the evidence id and the inputs. A dialog that the harness cannot reach is named in `coverage`.
- [ ] AC2 Given each dialog where AC1 shows that a click chooses, then the click gives the rows, the saved setting and the transcript row that AC1 shows. Where AC1 shows that it does not, the click does nothing. The trace is `Ba` in `chunk-mj5w9p1s.js`; the theme picker uses that list as `bt` (`chunk-d1n3ca8w.js`). Verify: replay AC1 in `terminal_selection`, and compare the state after a click with the state after the number key in an adapter test per dialog.
- [ ] AC3 In a list that scrolls, a click reaches the option that is drawn in that row. A preview that follows the focus, as the theme picker's does, ends as AC1 shows. Verify: adapter tests with the Model picker scrolled by one and a click on its first and last visible option.
- [ ] AC4 The settle time of 107 holds in these dialogs, and a drag selects text and chooses nothing. Verify: a test with a controlled clock on the theme picker. `screen_selection_model_title` and the menu steps of `screen-selection-120x40.json` pass unchanged.
- [ ] AC5 This ticket changes the terminal test target `terminal_selection`. `terminal_theme`, `terminal_model`, `terminal_sessions`, `terminal_exit`, `terminal_renderer`, `terminal_tool_rows` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC6 R22 in the ledger names the new tests and loses this part of its gap. The gap keeps what takes no click yet: the lists of `/permissions`, `/memory`, `/hooks`, `/mcp`, `/plugin`, `/skills`, `/rewind` and `/resume`, the tabs, the dialogs before the first composer and the hover of an option. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness and raw SGR reports (ADRs 0001 and 0083), and one adapter test per dialog. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Scope

Owns: screen/dialog-option-clicks.
Changes most: `Conversation::panel_rows` and its neighbours in `conversation/panels.rs`, which name the options of each dialog.
Touches shared: the rows of the dialogs named under Interfaces.
Out of scope: Ryuzi's own dialogs (`/connect`, accounts, Combos and the transfer consent), the lists that AC6 names, and new options.

## Open questions

None.
