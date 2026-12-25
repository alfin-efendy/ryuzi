---
id: f02-terminal-interaction/132
type: story
title: "A plan's tables fit the screen"
status: ready-for-agent
blocked_by: []
covers: [R13]
areas: [markdown/plan-tables]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 132: A plan's tables fit the screen

## Outcome

A plan with a wide table can be read before it is approved. Demo path: let the model present a plan whose table is wider than the terminal. In the `Ready to code?` dialog the cells wrap inside their columns, and no row runs off the screen.

## Why

A person approves a plan from this dialog, and part of a wide table is not visible there. Ticket 118 fitted the tables of replies only. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction R13.

## Interfaces

Consumes:
- `markdown::layout` with `Tables::Fitted` (existing, from ticket 118).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `plan-table-120x40.json` in `tests/fixtures/terminal/` first, with the cases listed under Edge cases to pin. Verify: the fixture gives the whole rows of each case, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given a plan with a table wider than the dialog, then the dialog draws the table as AC1 records it. In the trace, the dialog fits it to the terminal's width less four cells. Verify: an adapter test replays the dialog.
- [ ] AC3 Given that plan approved or rejected, then the transcript draws its table as AC1 records it. Verify: adapter tests replay both.
- [ ] AC4 A plan without a table, and one whose table fits, look as before in all three places. Verify: the existing tests of the plan dialog and of approved and rejected plans pass unchanged.
- [ ] AC5 The keys that scroll the plan still reach its last row, and a copy of an approved plan joins its wrapped prose as before. Verify: a test scrolls a plan whose table grew by wrapping, and the existing copy tests pass.
- [ ] AC6 This ticket changes the terminal test target `terminal_plan`. `terminal_selection`, `terminal_sessions`, `terminal_screen_reader` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC7 R13 in the ledger names the new tests and loses this part of its gap. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases, in fullscreen:

- A table with one long cell, and a table so narrow that it fits.
- The dialog, the approved plan and the rejected plan.
- A table with so many columns that a reply would show its list form.

## Scope

Owns: markdown/plan-tables.
Changes most: the function in `plan.rs` that builds the dialog's text, and `approved_rows` and `rejected_rows` beside it.
Out of scope: how a table is fitted (118), and the screen-reader mode (134).

## Hints (may be stale)

`plan.rs` calls `markdown::rows` at about lines 218 and 613 and `markdown::joined_rows` at about line 596. In the reference, search `chunk-7efwbsvy.js` for `Ready to code?` and the `bf` beside it.

## Open questions

None.
