---
id: mods/25
type: story
title: "Boxes are laid out as the contract says"
status: ready-for-agent
blocked_by: [24]
covers: [R31]
areas: [panes/layout]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: Boxes are laid out as the contract says

## Outcome

A mod lays out its pane with rows, columns, gaps, borders and widths, and the shell places them as Claude Code does. Demo path: run a mod that draws two bordered boxes side by side with a gap of 2, and compare the screen with the recording of the same mod.

## Why

Both published mods build their whole pane from Box. Spec: mods R31, "How the elements look".

## Interfaces

Consumes (exists at this ticket's base):
- the element painter: a tree and a width go in, cells come out (from 24)
- the check of a tree, which names the element, prop or child that makes it invalid (from 24)
Produces (exact, because 36 and 43 build on it):
- every prop of Box of the contract except `hover` and `overflowY`

## Acceptance criteria

- [ ] AC1 Given each prop of Box that the contract lists for the layout, the size, the margins, the padding, the gaps, the border and the position, then a tree with it gives the cells of the recording of AC4. Verify: a test at the painter's interface with at least one tree for each prop.
- [ ] AC2 Given a step such as `md` in `gap`, `margin` or `padding`, then it is 2 cells across and 1 down, and the others are as the contract says. Verify: a test at the painter's interface for the five steps both ways.
- [ ] AC3 Given a Box wider than the pane, a width of 0, a negative `left` and a text beside a border, then nothing is drawn outside the pane's columns. Verify: a test at the painter's interface with random trees and a fixed seed.
- [ ] AC4 Given Ryuzi's own test mod in the reference build 2.1.358, then a fixture holds its screens for the trees of AC1, recorded with the repository's capture tools. Verify: the fixture exists, and the pull request names the recording steps and the build.
- [ ] AC5 Given taffy 0.17.0 or a later version in the manifests, then `cargo deny` and `cargo-machete` pass and the notices file names it. The pull request names the growth of the release executable. Verify: both commands, and the two file sizes.

## Test seam

The painter's own interface: a tree and a width go in, and cells come out. AS2 of the root spec for one pane with borders.

## Edge cases to pin

- A percentage as a width inside a Box without a width.
- `position: 'absolute'` paints over the children before it and takes no room.
- `display: 'none'`, and a Box of no children.
- `mono` and `blur` are taken and change nothing.

## Scope

Owns: panes/layout.
Touches shared: the workspace manifest, the lockfile and the notices file (taffy).
Out of scope: `hover` and the scrolling of a body (36), and the wrapping of Text (26).

## Open questions

None.
