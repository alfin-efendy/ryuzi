---
id: mods/33
type: story
title: "A pane stands above the prompt on a narrow or classic screen"
status: ready-for-agent
blocked_by: [32]
covers: [R26, S3]
areas: [panes/inline]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: A pane stands above the prompt on a narrow or classic screen

## Outcome

On a screen of fewer than 110 columns and in the classic screen, a pane stands in a border above the prompt. Demo path: open a pane on a screen of 160 columns, make the window 100 columns wide, and see the pane move above the prompt and back.

## Why

Most terminals are narrower than 110 columns, and a pane must be usable there. Spec: mods R26, S3, and the two screen rows on widths under "Behaviour, edge cases and errors".

## Interfaces

Consumes (exists at this ticket's base):
- the pane host, which owns the right column, its width, its focus and its keys, and draws the occupant that it shows (from 23)
- the row of tabs, and the order in which the keys visit the panes (from 32)
Produces (exact, because 34, 37 and 40 build on it):
- the place of a pane above the prompt, with `placement: 'inline'`

## Acceptance criteria

- [ ] AC1 Given an open pane, when the screen becomes 109 columns wide, then the column closes. The shown pane stands above the prompt in a rounded border with `✕` in its top line, and the hook gets `placement: 'inline'` and the new `bodyColumns`. At 110 columns it stands beside the transcript again. Verify: a test at AS2 that changes the size.
- [ ] AC2 Given a screen of 40 rows and a tree of 1 row, then the pane has 5 rows. With a tree of 60 rows it has 13 in fullscreen and 29 in the classic screen. Between the two the height follows the tree. Whether the border counts is as in the recording of AC6. Verify: a test at the shell's own seam for both screens.
- [ ] AC3 Given `rows: 8` of the mod, then the pane has 8 rows within the same bounds. Given `ctrl+x up` or `ctrl+x down`, then the height of the user holds for every pane. Verify: a test at AS2.
- [ ] AC4 Given two panes, then the tabs stand inside the border, and the keys, the focus and the mouse act as in the column. In the classic screen the keys do so without a mouse. Verify: a test at AS2 for both screens.
- [ ] AC5 Given the changes of `/diff` as the shown tab when the screen becomes narrow, then their box about the narrow screen stands there as at the base, and `ctrl+x tab` goes to the mods' panes. Given `/diff` below 110 columns, then it answers as at the base and opens no tab. Verify: a test at AS2.
- [ ] AC6 Given the same test mod in the reference build 2.1.358, then a fixture holds its screens at 100 by 40 in both screens. Verify: the fixture exists, and the pull request names the recording steps.

## Test seam

AS2 of the root spec for the changes of size, and the shell's own in-process seam for the heights.

## Edge cases to pin

- A screen of 15 rows: the prompt keeps its room, and the pane is cut.
- `placement: 'full'` and `'widget'` of `$.ui.open` are taken and change nothing.
- In the classic screen a redraw of the pane leaves no old rows in the scrollback.
- A permission question stands in the prompt's place: the pane stays above it or gives way as the recording shows.

## Scope

Owns: panes/inline.
Touches shared: the frame of both screens.
Out of scope: the `/diff` panel of the classic screen, which stays as it is, and the screen reader (40).

## Open questions

None.
