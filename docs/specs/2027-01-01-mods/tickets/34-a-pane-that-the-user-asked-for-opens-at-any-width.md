---
id: mods/34
type: story
title: "A pane that the user asked for opens at any width"
status: ready-for-agent
blocked_by: [15, 33]
covers: [R26]
areas: [panes/asked]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: A pane that the user asked for opens at any width

## Outcome

A pane that opens because the user typed a command, sent a prompt or pressed a button appears at any width, and Ryuzi remembers it for the next Session. Demo path: on a screen of 100 columns, type the command of a mod that opens a pane, and see it above the prompt.

## Why

A pane that opens alone must not take a small screen, and one that the user wanted must not stay away. Spec: mods R26, D44, and the row `pluginPanes.asked` under "Data model".

## Interfaces

Consumes (exists at this ticket's base):
- the event `command.run` for every slash command, built-in ones included, with its `origin` and `presentation` (from 15)
- the place of a pane above the prompt, with `placement: 'inline'` (from 33)
- The global state file of the profile (existing).
Produces (exact, because 44 and 45 build on it):
- `pluginPanes.asked` in the global state file: the panes that the user opened, at most 64

## Acceptance criteria

- [ ] AC1 Given a screen of 80 columns and a command that the user typed, then the pane that the mod opens in its hook appears. The same holds for a typed prompt and for a press of the mod's own button. Verify: a test at AS2 for the three.
- [ ] AC2 Given `$.ui.open` 900 ms after the hook for the user's act has ended, then the pane appears. Given 1,100 ms, then it counts as opened by the mod alone. Verify: a test at the host's interface with a clock of its own.
- [ ] AC3 Given a pane that the user asked for once, then in the next Session the mod alone opens it from 110 columns on. Verify: a test at AS2 with two Sessions at 120 columns.
- [ ] AC4 Given that the user closes that pane, then the entry goes, and in the next Session it opens alone only from 144 columns on. A close by the mod leaves the entry. Verify: a test at AS2 that reads the state file.
- [ ] AC5 Given a 65th pane, then the oldest entry goes. Verify: a test at the file's interface.

## Test seam

AS2 of the root spec with a temporary profile, and the host's interface for the time.

## Edge cases to pin

- A press in another mod's pane does not count for this one.
- A pane that waits undrawn appears when the user types the command that opens it.
- A state file that cannot be written: the pane opens all the same, and the debug log says so.

## Scope

Owns: panes/asked.
Touches shared: the global state file.
Out of scope: remembering the size of a pane.

## Open questions

None.
