---
id: mods/32
type: story
title: "Several panes and the changes of `/diff` share one column"
status: ready-for-agent
blocked_by: [27]
covers: [R27, S1, S2]
areas: [panes/tabs]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: Several panes and the changes of `/diff` share one column

## Outcome

With two panes open, or a pane and `/diff`, the column has a row of tabs, and the user changes between them with a click or `ctrl+x tab`. Demo path: start a mod with a pane on a wide screen, run `/diff`, and click from one tab to the other.

## Why

There is one place beside the transcript, and the user decides what it shows. Spec: mods R27, S2.

## Interfaces

Consumes (exists at this ticket's base):
- the pane host, which owns the right column, its width, its focus and its keys, and draws the occupant that it shows (from 23)
- the focus of a place, with its ring of buttons and fields (from 27)
Produces (exact, because 33 and 41 build on it):
- the row of tabs, and the order in which the keys visit the panes

## Acceptance criteria

- [ ] AC1 Given two panes, then the top row has both titles in the order in which they were opened, the shown one inverse and bold, and `✕` at the right. With one pane there is no tab. With `/diff` alone the column is the one of the base. Verify: a test at AS2 that compares the screens.
- [ ] AC2 Given more tabs than the row holds, then it ends with `2 more`, with the right number, and the shown tab is always in it. Verify: a test at AS2 with seven panes.
- [ ] AC3 Given a new pane, then it becomes the shown one, unless the user is in another pane. Given `$.ui.open` of an open id, then its title changes and the shown pane stays. Given that the shown pane closes, then the one that was opened last is shown. Verify: a test at AS2 for each.
- [ ] AC4 Given changes that open by themselves after a file changed, then they get a tab, and the mod's pane stays the shown one. Verify: a test at AS2 with a Turn that writes a file.
- [ ] AC5 Given `/diff`, then its tab has the title `Diff` and becomes the shown one, and the output is `Diff panel shown`. A second `/diff` closes it with `Diff panel hidden`. Verify: a test at AS2.
- [ ] AC6 Given two panes and the prompt, then `ctrl+x tab` goes into the shown pane, then to the next one, and then back to the prompt. A click on a tab shows its pane. Verify: a test at AS2.
- [ ] AC7 Given a screen of 160 columns, then a pane that was opened with `columns: 60` has 60 cells, and one with `columns: 120` has 72. Given `ctrl+x left` at 60 cells, then the column has 64, and this width holds for every tab and wins over `columns` until the program ends. Verify: a test at AS2.

## Test seam

AS2 of the root spec: the shell on conhost with Ryuzi's own test mods.

## Edge cases to pin

- A title with wide characters, one of 4,096 characters, and an empty one, which shows the id.
- The mod of the shown pane is switched off while the changes are open: the changes are shown.
- On a screen of 110 columns the transcript keeps at least 60 cells, whatever a mod or the user asks for.

## Scope

Owns: panes/tabs.
Touches shared: the command `/diff` and the opening of the changes by themselves.
Out of scope: tabs above the prompt (33), and tabs for several repositories in `/diff`, which are f08-tool-authorization/35.

## Open questions

None.
