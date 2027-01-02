---
id: mods/36
type: story
title: "A pane scrolls and answers the pointer"
status: ready-for-agent
blocked_by: [25, 27]
covers: [R31, R32, S1]
areas: [panes/scroll]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: A pane scrolls and answers the pointer

## Outcome

A tree that is longer than its pane scrolls with the keys and the wheel, and what lies under the pointer changes its look without the mod. Demo path: run a mod that draws 200 lines and a Box with `hover`, scroll to the end, and move the pointer over the Box.

## Why

The panes of both published mods are longer than a screen. Spec: mods R32 (the scroll keys), S1 ("Longer than the room"), R31 (`hover`, `overflowY`).

## Interfaces

Consumes (exists at this ticket's base):
- the focus of a place, with its ring of buttons and fields (from 27)
- every prop of Box of the contract except `hover` and `overflowY` (from 25)
- every prop of Text of the contract except `hover` (from 26)
Produces (exact, because 37 and 43 build on it):
- the scrolling of a place, with `scroll.offset` and `scroll.bodyRows` in its props
- `hover` of Box, Text and Button, and `overflowY` of one Box of a pane

## Acceptance criteria

- [ ] AC1 Given a tree of 200 rows in a pane with the focus, then Up, Down, PageUp, PageDown, Home and End scroll, and the wheel scrolls it without the focus. Verify: a test at AS2 for each.
- [ ] AC2 Given one Box with `overflowY: 'scroll'`, then only its content scrolls and the rows around it stay. A second such Box makes the tree invalid. Verify: a test at AS2 and one at the check's interface.
- [ ] AC3 Given a redraw, then the place stays where the user scrolled to, and `scroll.offset` and `scroll.bodyRows` tell it to the hook. A tree that became shorter stands at its new end. Verify: a test at AS2.
- [ ] AC4 Given Tab to a button that is out of sight, then the pane scrolls to it. Verify: a test at AS2.
- [ ] AC5 Given `hover` on a Box with a `key`, a Text and a Button, then the pointer over the keyed Box gives them the style of `hover`, no hook runs, and it goes when the pointer leaves. Elements with one `scope` change together, and a Box with `display: 'none'` and `hover: { display: 'flex' }` appears. Verify: a test at AS2 that counts the hook's runs.

## Test seam

AS2 of the root spec for keys, wheel and pointer, and the painter's interface for the styles.

## Edge cases to pin

- The transcript does not scroll when the wheel is over a pane.
- A Raster in a scrolled body is cut at the edge of the body.
- The classic screen has no pointer, so `hover` has no effect there.

## Scope

Owns: panes/scroll.
Touches shared: the mouse of the shell.
Out of scope: the scrolling of the band (37).

## Open questions

None.
