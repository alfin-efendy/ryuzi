---
id: mods/23
type: task
title: "The right column takes more than the changes of `/diff`"
status: ready-for-agent
blocked_by: []
covers: [R27]
areas: [panes/host]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: The right column takes more than the changes of `/diff`

## Outcome

The column at the right of the transcript, its width, its focus and its keys belong to a pane host, and the changes of `/diff` are its one occupant. Nothing changes on the screen. Demo path: none for a user. A reviewer reads that `/diff` passes every test that it has today.

## Why

A mod's pane needs the place, the widths, the keys and the mouse that the column of `/diff` has, and that column is built for one content. Spec: mods "Modules and interfaces" (the pane host), R27.

## Interfaces

Consumes (exists at this ticket's base):
- The column of `/diff` with its widths, its keys `ctrl+x tab`, `ctrl+x` with an arrow and `ctrl+x x`, and its mouse (existing).
Produces (exact, because 24, 32 and 33 build on it):
- the pane host, which owns the right column, its width, its focus and its keys, and draws the occupant that it shows
- an occupant, which gives its title, its rows for a width, and what its keys and clicks do

## Acceptance criteria

- [ ] AC1 Given an occupant that a test gives to the host, then the column shows its title and its rows. The occupant gets the keys while the column has the focus, and each click with its row and cell. Verify: a test in the shell's own seam with an occupant of three rows.
- [ ] AC2 Given the module of the host, then it names nothing of the changes of `/diff`, and the changes reach the column only as an occupant. Verify: a test that fails when the host's module names the diff panel.
- [ ] AC3 Given an occupant that closes, then the transcript has the whole width again, and the next occupant has the width that the user set for the one before. Verify: a test in the shell's own seam.

## Test seam

The shell's own in-process seam for the host. Guard: every test of the shell that exists at the base passes without a change to what it expects, the conhost tests of the column included. The screens of `/diff` at 160, 110 and 109 columns, in fullscreen and in the classic screen, equal those of the base.

## Edge cases to pin

- A selection with the mouse that starts in the column stays in it.
- The column is hidden in the detailed transcript and comes back after it.

## Scope

Owns: panes/host.
Touches shared: the frame of the shell and the contexts of its keys.
Out of scope: tabs (32), and a second occupant (24).

## Hints (may be stale)

- `diff_panel/side.rs`, `diff_panel/beside.rs`, `Frame.beside` and `Frame::draw_beside` in `view.rs`, and `focused_contexts` in `shell.rs`, all under `apps/cli/src/adapters/input/tui/`.
- f02-terminal-interaction/172 gives this column a width that is kept. Whichever lands second takes the other's work over.

## Open questions

None.
