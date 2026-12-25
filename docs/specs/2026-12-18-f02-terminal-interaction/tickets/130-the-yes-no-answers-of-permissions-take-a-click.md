---
id: f02-terminal-interaction/130
type: story
title: "The Yes and No answers of /permissions take a click"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [dialogs/permissions-answers]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 130: The Yes and No answers of /permissions take a click

## Outcome

In `/permissions` a click answers the question that trusts a directory, and the questions that delete a rule or remove a directory where the reference takes one. Demo path: open `/permissions`, add a directory, and click the option that declines. The directory is not added and the list is back.

## Why

Other questions with a Yes and a No take a click since ticket 108, and here the click does nothing. The risk is high because Yes can delete a rule or give access to a directory. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes:
- `Options` in `option_clicks.rs`, and `trust_question` in `permissions.rs`, which already records the cells of its options (existing).

Produces:
- Every answer of `/permissions` that takes a click records its cells in `Options`. (for 131 and 135)

## Acceptance criteria

- [ ] AC1 Record `permissions-answer-clicks-120x40.json` in `tests/fixtures/terminal/` first, with the cases listed under Edge cases to pin. Verify: the fixture gives the screen before and after each click and the settings file, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given the question that trusts a directory from `Add directory…`, when an option is clicked, then the panel acts as AC1 shows for that option. Verify: adapter tests replay each click and read the settings.
- [ ] AC3 Given the questions that delete a rule or remove a directory, when an option is clicked, then the panel acts as AC1 shows. When AC1 shows that the reference ignores the click, Ryuzi ignores it too. Verify: adapter tests replay each click and read the settings.
- [ ] AC4 No other cell of these screens chooses an answer. A click less than 300 ms after the question appeared, the click that brings the window to the front, and a drag choose nothing. Verify: a test writes the option under every cell at 120x40 and 80x24, and further tests cover the three cases.
- [ ] AC5 The keys and the texts of the panel stay the same. The dialog of `/add-dir` keeps its clicks. Verify: their existing tests pass unchanged.
- [ ] AC6 This ticket changes the terminal test target `terminal_selection`. `terminal_access`, `terminal_shell`, `terminal_questions` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC7 R22 in the ledger names the new tests and loses this part of its gap. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository. Each recording uses its own profile and a temporary directory.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases, in fullscreen:

- A click on each option of the trust question, with the focus on it and on another option.
- A click on `Yes` and on `No` when a rule is deleted.
- A click on `Yes` and on `No` when a directory is removed.
- A click in the first and in the last column of an option's row, and on the title.

## Scope

Owns: dialogs/permissions-answers.
Changes most: `Permissions::rows_in` in `permissions.rs`.
Touches shared: `conversation/clicks.rs`.
Out of scope: clicks on the rule list and the tabs, which are not recorded, and the hover (131).

## Hints (may be stale)

The trust question is drawn into a discarded `Options` at about line 580 of `permissions.rs`, and `yes_no` draws the other answers. The reference reaches the trust question through `sTn` in `chunk-edc31d1t.js` and `Ts` in `chunk-5evxgd5d.js`.

## Open questions

None.
