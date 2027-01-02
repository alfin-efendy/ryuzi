---
id: mods/24
type: story
title: "A mod opens a pane beside the transcript"
status: ready-for-agent
blocked_by: [05, 08, 14, 23]
covers: [R17, R26, R30, R31, S1]
areas: [panes/open]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: A mod opens a pane beside the transcript

## Outcome

A mod opens a pane, and the shell shows its text beside the transcript on a wide screen. The screen never waits for it. Demo path: start the shell on a screen of 160 by 40 with a mod that opens `demo` at `session.start` and draws three lines. See them at the right of the transcript.

## Why

The first thing that a mod draws: one path from a hook to cells. Spec: mods R26, R30, R31, R17 (`ui.render`), S1.

## Interfaces

Consumes (exists at this ticket's base):
- the mods of a shell Session, loaded after the first screen, with `surface: 'terminal'` and `isInteractive: true` (from 05)
- the chain of hooks, in which `next(e)` runs what is beneath (from 08)
- the end of a mod that Ryuzi switches off, of which the shell is told once (from 14)
- the pane host, which owns the right column, its width, its focus and its keys, and draws the occupant that it shows (from 23)
- an occupant, which gives its title, its rows for a width, and what its keys and clicks do (from 23)
Produces (exact, because 25 to 39 build on it):
- the event `ui.render` for the component `Pane`, and `$.ui.resolve(e)` with the elements that Ryuzi has
- `$.ui.open`, `$.ui.close` and `$.ui.invalidate`
- the element painter: a tree and a width go in, cells come out
- the reading of a colour, which takes `#rrggbb`
- the check of a tree, which names the element, prop or child that makes it invalid
- the last valid tree of a place, which the shell draws without waiting for the mod

## Acceptance criteria

- [ ] AC1 Given a screen of 160 by 40 and a mod that opens `demo` with the title `Demo` at `session.start`, then the column stands at the right with `✕` at the end of its top row, and the mod's text beneath it. `$.ui.open` answers `{ isPlaced: true }`. Verify: a test at AS2 that compares the screen.
- [ ] AC2 Given the same at 143 columns, then no column opens and the answer is `{ isPlaced: false }` with a reason that names both widths. When the terminal becomes 144 columns wide, the pane appears. Verify: a test at AS2 that changes the size.
- [ ] AC3 Given the hook, then `e` has `component: 'Pane'`, the pane's id as `requestId`, `surface: 'terminal'`, `viewport`, and the props `title`, `bodyColumns`, `placement: 'dock'`, `scroll` and `view`. `bodyColumns` is the number of cells inside the frame. Verify: a test at AS2 with a mod that draws its props.
- [ ] AC4 Given a mod that loops without end in its `ui.render` hook, then a typed letter appears within 100 ms and the pane keeps its last valid tree until the mod is switched off. Then the pane goes. Verify: a test at AS2 with a shorter bound.
- [ ] AC5 Given a tree with an element, a prop or a child that is not allowed, a tree of 20,001 elements, of 65 levels or of 100,001 characters, then the hook is skipped, the debug log names the plugin and what was wrong, and the last valid tree stands. Before the first valid tree the body is empty. Verify: a test at the check's interface for each, and one at AS2.
- [ ] AC6 Given Text with a colour and a background as `#rrggbb` and with `bold`, `dimColor`, `italic`, `underline`, `strikethrough` and `inverse`, and a Box with `flexDirection` `row` or `column`, then the cells have them. A Box without props lays its children in a row. Verify: a test at the painter's interface for each.
- [ ] AC7 Given `$.ui.invalidate('ui.render')`, then the hook runs again and the new tree is drawn. Given `/clear`, then the pane stays. Given `ctrl+o`, then it is hidden until the detailed transcript closes. Verify: a test at AS2.
- [ ] AC8 Given `ctrl+x x`, a click on `✕` or `$.ui.close({ id })`, then the pane goes. Given an id with a space or of 65 characters, a title of 4,097 characters or with a control character, or the id of another plugin's pane, then `$.ui.open` rejects and says why. Given a print run, then it answers `{ isPlaced: false }` with a reason that starts with `no-surface`. Verify: a test at AS2 and one at AS5.

## Test seam

AS2 of the root spec: the shell on conhost with a plugin folder. The painter's own interface for the cells, and AS5 for a print run.

## Edge cases to pin

- `$.ui.open` for an id that is open changes the title and opens no second pane.
- Control characters in a text are left out, and a character of two cells that does not fit in the last cell leaves a space.
- A hook that returns `null` or a plain text: the first draws nothing, the second a line.
- `rows` or `columns` that is no positive whole number makes `$.ui.open` reject.
- A tree of an element that Ryuzi does not have yet, such as Markdown, names it in the debug log.

## Scope

Owns: panes/open.
Touches shared: the frame of the shell, the table of names and the coverage list.
Out of scope: what 25 to 27 add to the elements, tabs (32), other places (33), a pane that the user asked for (34), and the event `ui.close` (35).

## Open questions

None.
