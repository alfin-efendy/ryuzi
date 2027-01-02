---
id: mods/40
type: story
title: "The screen reader hears what mods draw"
status: ready-for-agent
blocked_by: [35, 37, 38, 39]
covers: [R35]
areas: [mods/screen-reader]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: The screen reader hears what mods draw

## Outcome

With the screen reader on, a user reads a mod's pane as lines of text and uses its buttons. Demo path: start the shell with `--ax-screen-reader` and a mod that opens a pane, and read its title, its lines and the labels of its buttons.

## Why

A pane must not be closed to a user who cannot see it. Spec: mods R35, D27, D28, D52.

## Interfaces

Consumes (exists at this ticket's base):
- the event `ui.close` with its `origin` and `value`, and the answer of `$.ui.open` with `wait` (from 35)
- the event `ui.render` for the component `AbovePrompt`, and the band that holds the rows of every mod (from 37)
- the event `ui.render` for the component `PromptHint` (from 38)
- `$.ui.toast` and `$.ui.status`, and `$.ui.log` as a dim line of the transcript (from 39)
- The renderer for the screen reader (existing).
Produces (exact, because 43 builds on it):
- the text form of a tree: its texts line by line, its buttons by their labels and its fields by label and value

## Acceptance criteria

- [ ] AC1 Given a pane that opens, then the output has its title, its text line by line and the label of each button, once, above the prompt. A Raster gives no line. Verify: a test at AS2 with the screen reader on that compares the output.
- [ ] AC2 Given ten redraws of that pane, then the output has no new line. Given that the user goes into the pane, then it is written again with its newest tree. Verify: a test at AS2.
- [ ] AC3 Given the focus on a button or a field, then its label is written, Enter presses it, and a closed pane says that it closed. Verify: a test at AS2.
- [ ] AC4 Given the band, then it is written in the same way. A toast and a log line are written once as a line of text, and a status and the hint line with the footer. Verify: a test at AS2 for each.
- [ ] AC5 Given the hook, then `placement` is `inline`, and a pane that the user did not ask for follows the same widths as on another screen. Verify: a test at AS2 at 120 and at 160 columns.

## Test seam

AS2 of the root spec with the screen reader on.

## Edge cases to pin

- Borders and the background of a Box give no characters.
- Text that is only drawn on `hover` is left out.
- Two buttons side by side stand on one line with a space between them.

## Scope

Owns: mods/screen-reader.
Touches shared: the renderer for the screen reader.
Out of scope: the other renderers.

## Open questions

None.
