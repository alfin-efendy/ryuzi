---
id: mods/30
type: story
title: "A mod paints a picture of cells"
status: ready-for-agent
blocked_by: [24]
covers: [R31, R37, R38]
areas: [panes/raster]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: A mod paints a picture of cells

## Outcome

A mod paints a picture of coloured cells in its pane and changes it many times a second without its hook running again. Demo path: run a mod that draws a Raster of 72 by 18 and moves a bright column across it with `$.ui.blit`, and watch it move.

## Why

The live map of `claude-security` is such a picture. Spec: mods R31 (Raster), R38, R37.

## Interfaces

Consumes (exists at this ticket's base):
- the element painter: a tree and a width go in, cells come out (from 24)
- the check of a tree, which names the element, prop or child that makes it invalid (from 24)
- the last valid tree of a place, which the shell draws without waiting for the mod (from 24)
Produces (exact, because 43 and 44 build on it):
- the element Raster with the props of the contract
- `$.ui.blit`

## Acceptance criteria

- [ ] AC1 Given `cells` with characters, inks and grounds, then each cell of the screen has them, and `0x01000000` is the terminal's own colour. What does not fit in the pane is cut. Verify: a test at the painter's interface.
- [ ] AC2 Given 0 or 513 columns, 257 rows, a `cells` of another length, text that is not base64, or a character of two cells, then the tree is invalid. Verify: a test at the check's interface for each.
- [ ] AC3 Given `$.ui.blit` with the pane's id, the Raster's key and new cells, then the screen changes, no `ui.render` hook runs, and the next redraw of the pane starts from the mod's tree. Verify: a test at AS2 that counts the hook's runs.
- [ ] AC4 Given a Raster that is not on the screen, or cells of another size, then `blit` answers `{ deny }` with the reason. Verify: a test at AS2.
- [ ] AC5 Given 300 calls of `blit` in one second, then at most 120 are taken, at most 60 pictures are drawn, and the last one stands at the end. Verify: a test at the host's interface with a clock of its own.
- [ ] AC6 Given a terminal without 24-bit colour, then the colours are the nearest ones that it has. Verify: a test at the painter's interface.
- [ ] AC7 Given a release build on one named PC and a pane with a Raster of 72 by 18 cells that changes in each frame, then the median of 100 frames is at most 2 ms longer than without the Raster. Verify: run by hand with the frame timing of the shell, with both numbers in the pull request.

## Test seam

The painter's and the host's own interfaces, and AS2 of the root spec for the screen.

## Edge cases to pin

- A Raster in a pane that is not the shown tab: `blit` answers `{ deny }`.
- A cell whose character is a control character or a half of a pair.

## Scope

Owns: panes/raster.
Touches shared: none.
Out of scope: Image and Client, which belong to the third spec.

## Hints (may be stale)

- `RYUZI_FRAME_TIMING_LOG` in `apps/cli/src/adapters/output/frame_timing.rs` writes the time of each frame.

## Open questions

None.
