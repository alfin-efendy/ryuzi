---
id: f02-terminal-interaction/150
type: story
title: "The lists of /plugin, /skills, /rewind, /resume and /export take a click"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [dialogs/list-clicks-two]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 150: The lists of /plugin, /skills, /rewind, /resume and /export take a click

## Outcome

A click on a row of these lists does what Enter on it does. Demo path: open `/resume`, click the third Session, and it opens.

## Why

They are the other half of the lists that the ledger names without a click. `/resume` also draws before the first composer, where no dialog takes a click yet. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes (exists at this ticket's base):
- The option cells that a dialog records while it draws, and the rules for an early click, a drag and the click that brings the window to the front (`option_clicks.rs`, existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in fullscreen, when a row that has the focus, one that has not, a view's tab, a scroll mark and an empty cell of `/plugin`, `/skills`, `/rewind`, `/resume` and `/export` are clicked, and the same rows of the list that `--resume` opens at the start, then the screen, the Session that opens and the files after each step are recorded. Verify: the new fixture tests/fixtures/terminal/session-and-plugin-list-clicks-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each click, then the list acts as recorded. Verify: a test at the terminal seam compares the fixture for each list.
- [ ] AC3 Given a click in `/rewind`, then it opens the confirmation and restores nothing by itself. Given a click in `/plugin` on an action, then the same question comes as with Enter. Verify: a test reads the workspace and the profile after the click.
- [ ] AC4 Given the wheel over one of these lists, then that list scrolls and the transcript does not. Verify: the same test.
- [ ] AC5 Given a click less than the settle time after the list opened, a drag, or the click that brings the window to the front, then nothing is chosen. Verify: tests at the adapter seam with a controlled clock.
- [ ] AC6 The ledger row of R22 cites the fixture and tests and loses these lists from its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: dialogs/list-clicks-two.
Touches shared: `option_clicks.rs`.
Out of scope: the lists of 149, the first-run screens, and Ryuzi's own panels.

## Open questions

None.
