---
id: f02-terminal-interaction/129
type: story
title: "A long Model list shows and pages its hidden rows"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [dialogs/model-list-pages]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 129: A long Model list shows and pages its hidden rows

## Outcome

A Model list that does not fit says how many Models are hidden above and below, and a click on that row shows them. Demo path: open `/model` with more Models than fit, and click `↓ N more`. The next Models appear and none is chosen.

## Why

Ryuzi cuts the list without a sign, so a person can miss a Model. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes:
- `Options` in `option_clicks.rs` and `rows_in` in `model_picker.rs` (existing).
- `tests/fixtures/terminal/dialog-option-clicks-120x40.json`, the cases whose names start with `ml-` (existing).

Produces:
- A click on a `more` row pages the list of the Model picker. (for 131)

## Acceptance criteria

- [ ] AC1 Given a list with hidden Models, then a row `↑ N more` stands above the shown ones and a row `↓ N more` below them, each only when it hides at least one. N counts Models, not rows and not Provider headings. Verify: a frame test for the first, a middle and the last part of a long list, with the words and the start column of the fixture.
- [ ] AC2 Given a click on `↓ N more`, then the list moves on by one page, the focus stands on the first Model of the new page and nothing is saved. Given a click on `↑ N more`, then it moves back by one page, and a focused Model that is still shown keeps the focus. Verify: replay `ml-more` and `ml-up` with Ryuzi's own Models.
- [ ] AC3 A drag on such a row selects text and does not page the list. The first and the last shown Model still take a click. Verify: replay `ml-moredrag`, `ml-first`, `ml-last` and `ml-d`.
- [ ] AC4 The keys act as before, and the focused Model is always visible, also at 80x24 and when its description wraps. Verify: the existing tests of the picker pass, and a frame test covers 80x24.
- [ ] AC5 This ticket changes the terminal test target `terminal_model`. `terminal_selection`, `terminal_theme`, `terminal_screen_reader` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC6 R22 in the ledger names the new tests and loses this part of its gap. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Adapter tests with a scripted catalog, and AS2 on conhost at 120x40 (ADRs 0001 and 0083). The recording exists. Its list has other Models and no Provider headings, so the tests compare the words, the paging and the focus, not the Models.

## Edge cases to pin

- A click on a `more` row less than 300 ms after the dialog opened does nothing, as for an option.
- A filter that leaves few Models: no `more` row.
- In the screen-reader mode the rows are read as text.

## Scope

Owns: dialogs/model-list-pages.
Changes most: `rows_in` in `model_picker.rs`.
Touches shared: `option_clicks.rs` and `conversation/clicks.rs`, for a click that pages.
Out of scope: the hover of an option (131), and the `N more` rows of other lists.

## Hints (may be stale)

`first` is worked out at about line 432 of `model_picker.rs`. In the reference the rows are `mm` in `chunk-158yfgs5.js` and `JXn` in `chunk-mj5w9p1s.js`.

## Open questions

None.
