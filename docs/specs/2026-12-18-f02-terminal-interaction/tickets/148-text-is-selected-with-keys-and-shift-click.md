---
id: f02-terminal-interaction/148
type: story
title: "Shift+Left and a Shift-click select text without a drag"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [selection/keyboard-cursor]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 148: Shift+Left and a Shift-click select text without a drag

## Outcome

In fullscreen, Shift+Left at an empty prompt shows a cursor in the transcript that the arrow keys move and extend, Ctrl+] opens the link under it, and a click followed by a Shift-click selects what lies between. Demo path: with an empty draft press Shift+Left, move to a URL and press Ctrl+]. The browser opens it.

## Why

Two entries of the changelog add this. 2.1.348: "Added keys to select text and open links in fullscreen mode: `Shift+Left` at an empty prompt shows a cursor to select from, and `Ctrl+]` opens the link under it". 2.1.345: "Added Shift-click to select text in fullscreen mode without dragging". 2.1.347 adds that "scrollbars, panel close buttons and slider arrows are easier to click". In Ryuzi a Shift-click clears the selection, as 2.1.337 did, and Shift with an arrow only extends one that the mouse made. The strings of 2.1.358 name the new action `selection:openLink`. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes (exists at this ticket's base):
- The selection's keys, the links of a screen cell and the opener (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in fullscreen, when Shift+Left is pressed on an empty draft and on a draft with text, when the arrows, Home, End, Page Up, Ctrl+Shift+Right, Enter, Ctrl+Shift+C, Esc and a letter follow, when Ctrl+] is pressed on a link, beside one and without the cursor, when a click is followed by a Shift-click above it, below it, after a scroll and on the draft, and when a press lands one cell beside the scroll bar, a panel's close mark and the arrows of a slider, then the cells, the copied text and the opened address are recorded. Verify: the new fixture tests/fixtures/terminal/selection-without-drag-120x40.json exists, names the reference build, and `make docs-check` accepts it. The opener is a stand-in that writes the address to a file.
- [ ] AC2 Given the cursor, then each key moves, extends, copies or ends the selection as recorded, and the draft stays empty. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given Ctrl+] with the cursor on a link, then the stand-in opener gets the address. Without the cursor the key does what the recording shows, and R69 keeps its meaning for a cloud artifact. Verify: the same test.
- [ ] AC4 Given a click and a Shift-click, then the text between them is selected and copied as recorded. A terminal that keeps Shift-clicks for itself sends none, and nothing changes. Verify: the same test.
- [ ] AC5 Given a press beside one of the targets, then it counts for the target as recorded, and a press one cell further does not. Verify: a test at the adapter seam for each target that Ryuzi draws.
- [ ] AC6 `selection:openLink` is a known action of the keybindings file, and its default key is the recorded one. Verify: a test of the action table.
- [ ] AC7 The ledger row of R22 cites the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: selection/keyboard-cursor.
Touches shared: the action table.
Out of scope: what a copy holds (147), and the classic renderer.

## Open questions

None.
