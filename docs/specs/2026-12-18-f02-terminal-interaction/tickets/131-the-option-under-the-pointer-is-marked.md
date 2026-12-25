---
id: f02-terminal-interaction/131
type: story
title: "The option under the pointer is marked"
status: ready-for-agent
blocked_by: [129, 130]
covers: [R22, R65]
areas: [dialogs/option-hover]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 131: The option under the pointer is marked

## Outcome

In fullscreen the option under the pointer has a coloured background, so a person sees what a click would choose. Demo path: open `/theme` and move the pointer over the list. The row under it is marked, and the focus does not move.

## Why

Options take clicks since tickets 107 and 108, but nothing shows which one the pointer is on. In the reference's source the row gets the background `userMessageBackground`, or inverse video without colours. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction R22 and R65.

## Interfaces

Consumes:
- A click on a `more` row pages the list of the Model picker. (from 129)
- Every answer of `/permissions` that takes a click records its cells in `Options`. (from 130)
- `Options` of the open prompt or dialog, and the pointer motion that already marks a tool result (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `option-hover-120x40.json` in `tests/fixtures/terminal/` first, with the cases listed under Edge cases to pin. Verify: the fixture gives the styled cells before and after each motion, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given an open prompt or dialog that takes clicks, when the pointer moves onto an option, then the cells and the style are those of AC1. When the pointer leaves the option, they go back. Verify: adapter tests replay each dialog of AC1.
- [ ] AC3 The hover moves no focus, chooses nothing and sends no request. The option that a click chooses is the one that is marked, unless AC1 shows a difference. Verify: a test compares the marked option with `Options::at` for every cell of one prompt and of one dialog.
- [ ] AC4 Without colours the option has the style that AC1 records with `NO_COLOR`. The classic renderer and a shell with mouse clicks switched off mark nothing. Verify: tests for the three cases.
- [ ] AC5 A motion that stays on the same option lays out no transcript again. Verify: a test counts the layouts, as `motion_reuses_the_drawn_transcript` does.
- [ ] AC6 This ticket changes the terminal test targets `terminal_questions` and `terminal_theme`. `terminal_selection`, `terminal_model`, `terminal_tool_rows`, `terminal_plan`, `terminal_exit` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC7 R22 and R65 in the ledger name the new tests and lose this part of their gaps. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository. The recording needs styles, so it runs once in true colour and once with `NO_COLOR`.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- The theme picker, a Model picker with a description that wraps, and a `more` row.
- A Bash permission prompt, a question with one choice, one with several choices, its submit row and a plan prompt.
- An option with the focus and one without it.
- The pointer on an option when the dialog opens and when it closes.
- The wheel or a key that moves the list under a pointer that stands still.

## Scope

Owns: dialogs/option-hover.
Changes most: the painting of an open panel in `view.rs`.
Touches shared: `option_clicks.rs`, and `Shell::mouse` in `shell.rs`.
Out of scope: dialogs that take no click, and a hover on a question's tab.

## Hints (may be stale)

In the reference the style is `Tv` with `ivt` in `chunk-158yfgs5.js`, the dialogs' rows are `Li` in `chunk-mj5w9p1s.js`, and the submit row is in `chunk-w66j2zem.js`. `result-hover-120x40.json` shows how the hover of a result was recorded.

## Open questions

None.
