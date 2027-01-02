---
id: mods/26
type: story
title: "Texts wrap and take the colours of the theme"
status: ready-for-agent
blocked_by: [24]
covers: [R31]
areas: [panes/text]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: Texts wrap and take the colours of the theme

## Outcome

A mod says how a long text is wrapped or cut and names its colours as the theme does, and the pane follows the user's theme. Demo path: run a mod that draws a long line with `wrap: 'truncate-middle'` in the colour `claude`, and change the theme with `/theme`.

## Why

Both published mods cut their lines and colour them by theme keys. Spec: mods R31 (Text), "How the elements look".

## Interfaces

Consumes (exists at this ticket's base):
- the element painter: a tree and a width go in, cells come out (from 24)
- the reading of a colour, which takes `#rrggbb` (from 24)
Produces (exact, because 27, 36 and 43 build on it):
- every prop of Text of the contract except `hover`
- the theme keys and every other form of a colour of the contract, in the colours of Ryuzi's theme

## Acceptance criteria

- [ ] AC1 Given each value of `wrap`, with a long line, a long word and wide characters, and `maxLines`, then the lines are those of the recording of AC4. Verify: a test at the painter's interface for each.
- [ ] AC2 Given `weight`, `dir`, and a Text inside a Text with another colour, then the cells are those of the recording. `size`, `mono` and `tabular` are taken and change nothing. Verify: a test at the painter's interface.
- [ ] AC3 Given a theme key, `rgb()`, `hsl()`, a colour name and `transparent`, then the cell has that colour in each of Ryuzi's themes, and the key `claude` is the accent colour. An unknown name is drawn in the default colour. Verify: a test at the painter's interface, and one with a theme of the user's own.
- [ ] AC4 Given Ryuzi's own test mod in the reference build 2.1.358, then a fixture holds its screens for the texts of AC1 and AC2, recorded with the repository's capture tools. Verify: the fixture exists, and the pull request names the recording steps and the build.
- [ ] AC5 Given `backgroundColor` of `$.ui.open`, then the whole body of the pane has that colour beneath its tree, and a value that is no colour makes the call reject. Verify: a test at AS2 and one at AS5.

## Test seam

The painter's own interface: a tree and a width go in, and cells come out.

## Edge cases to pin

- A width of 1, a text of spaces alone, and a line end inside a text.
- A terminal without 24-bit colour shows the nearest colour that it has.
- A theme that changes while the pane is open colours it anew without the mod's hook.

## Scope

Owns: panes/text.
Touches shared: the theme.
Out of scope: `hover` (36).

## Hints (may be stale)

- `Palette::token` in `apps/cli/src/adapters/input/tui/theme.rs` finds a colour by its name, and reads the built-in themes only.

## Open questions

None.
