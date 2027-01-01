---
id: f02-terminal-interaction/149
type: story
title: "The lists of /permissions, /memory, /hooks and /mcp take a click"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [dialogs/list-clicks-one]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 149: The lists of /permissions, /memory, /hooks and /mcp take a click

## Outcome

A click on a row of these panels does what Enter on it does, a click on a tab opens it, and the wheel scrolls the list under the pointer. Demo path: open `/permissions`, click the tab `Workspace` and click `Add directory…`.

## Why

The ledger names these lists as the ones without a click. Questions, prompts, the theme and Model pickers and the small dialogs take one since 2026-12. The changelog of 2.1.339 adds a rule for the wheel: "Fixed the mouse wheel scrolling lists and panels that the pointer isn't over in fullscreen". In Ryuzi an open panel takes every notch (`page` in `apps/cli/src/adapters/input/tui/shell.rs`). Spec: f02-terminal-interaction R22.

## Interfaces

Consumes (exists at this ticket's base):
- The option cells that a dialog records while it draws, and the rules for an early click, a drag and the click that brings the window to the front (`option_clicks.rs`, existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in fullscreen, when a row that has the focus, one that has not, a tab, a scroll mark, a heading and an empty cell of each of the four panels are clicked, and when the wheel turns over the list, over the transcript above it and over the composer, then the screen and the files after each step are recorded. Verify: the new fixture tests/fixtures/terminal/panel-list-clicks-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each click, then the panel acts as recorded, and a cell that the recording shows as inert does nothing. Verify: a test at the terminal seam compares the fixture for each panel.
- [ ] AC3 Given a click on a row that deletes a rule or trusts a folder, then it opens the same question as Enter and answers nothing by itself. Verify: a test reads the settings file after the click.
- [ ] AC4 Given a wheel notch, then the list or the transcript under the pointer moves, and nothing else. Verify: the same test.
- [ ] AC5 Given a click less than the settle time after the panel opened, a drag, or the click that brings the window to the front, then nothing is chosen. The option under the pointer is marked where a click chooses it. Verify: tests at the adapter seam with a controlled clock.
- [ ] AC6 The ledger row of R22 cites the fixture and tests and loses these lists from its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: dialogs/list-clicks-one.
Touches shared: `option_clicks.rs`.
Out of scope: the lists of 150, the settle time itself (152), and Ryuzi's own panels (`/connect`, accounts and Combos).

## Open questions

None.
