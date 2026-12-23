---
id: f02-terminal-interaction/121
type: story
title: "Digits choose in the fullscreen offer and the exit dialog"
status: ready-for-agent
blocked_by: []
covers: [R8, R60]
areas: [dialogs/digit-choices]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 121: Digits choose in the fullscreen offer and the exit dialog

## Outcome

A digit chooses the option with that number in the offer to use fullscreen and in the dialog that asks about running tasks at exit. Demo path: start a background command, exit, and press `2` in the dialog. The shell stays open.

## Why

Both dialogs number their options, but in Ryuzi the digits do not choose. The reference builds both on the same list as its other dialogs, where a digit chooses at once. Evidence: the orchestrator's ruling 8 after the third final review, on what ticket 108 left open. Spec: f02-terminal-interaction R8 and R60.

## Interfaces

Consumes:
- `fullscreen_offer.rs` and `background_exit.rs` with their options and keys (existing).

Produces:
- Both dialogs choose an option by its index, from a digit, Enter or a click. (for 122)

## Acceptance criteria

- [ ] AC1 Record the digits first. `fullscreen-offer-digits-120x40.json` in `tests/fixtures/terminal/` records each number, `0` and a number above the last option. `exit-dialog-digits-120x40.json` in `tests/fixtures/authorization/` already records `1` and `2`; add `3`, `0`, `4` and a digit with the focus on another option. Verify: the fixtures give the screen after each key and whether the process ended, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given the fullscreen offer, when a digit with an option is pressed, then the shell acts as AC1 shows for that option. `0` and a higher digit do nothing. The trace is the key handler `ii` in `chunk-mj5w9p1s.js`, which chooses at once. Verify: adapter tests replay each digit.
- [ ] AC3 Given the exit dialog, when a digit is pressed, then the shell takes the option that carries this number on Ryuzi's screen. Ryuzi shows `1. Exit and stop tasks` and `2. Stay` only, so `2` stays and `3` does nothing. The reference has a third option between them that moves the tasks to the background. Verify: adapter tests for `1`, `2`, `3` and `0`.
- [ ] AC4 Enter, Esc, the arrows and a click act as before in both dialogs. Verify: their existing tests pass unchanged.
- [ ] AC5 This ticket changes the terminal test target `terminal_renderer`, where one launch answers the offer with a digit. `terminal_default_renderer`, `terminal_monitor`, `terminal_exit`, `terminal_sessions`, `terminal_screen_reader`, `terminal_scrolling` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC6 R8 and R60 in the ledger name the new tests. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository. Each recording of the offer uses its own profile.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Scope

Owns: dialogs/digit-choices.
Changes most: the key handling of `fullscreen_offer.rs` and `background_exit.rs`.
Touches shared: `tui/tests/authorization.rs`, which holds the test `exit_dialog_digits`.
Out of scope: the digits of the rule destination and of `/add-dir`, which family F09 owns (f09-settings-and-policy/18 and /21), the theme picker, and moving tasks to the background at exit.

## Hints (may be stale)

The `coverage` of `fullscreen-offer-120x40.json` says that digits were not recorded. The offer is built in `twe` and the exit dialog in `Rfe`, both in `chunk-7efwbsvy.js`.

## Open questions

None.
