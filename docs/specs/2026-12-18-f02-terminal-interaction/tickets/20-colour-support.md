---
id: f02-terminal-interaction/20
type: story
title: "Colours follow the terminal's support and the colour variables"
status: ready-for-agent
blocked_by: [17]
covers: [R5]
areas: [theme/colour-support]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: Colours follow the terminal's support and the colour variables

## Outcome

The colours drawn follow the terminal's colour support and the colour variables (`NO_COLOR`, `FORCE_COLOR`, `COLORTERM`, `COLORFGBG`, the tmux true-colour and strikethrough overrides). The theme's colours are drawn as truecolor, 256-colour, 16-colour or no colour, and strikethrough is drawn or left out. Demo path: Start with each of the variables set in turn and compare the cell styles of a reply, a tool call and a diff with the recording.

## Why

R5 is unmeasured: nothing records the colour variables, and Ryuzi reads none of them. This ticket records them first. The comparator takes its colour level from its colour library's own detection (`FORCE_COLOR`, `COLORTERM`, `TERM`, `TERM_PROGRAM` and the Windows release), then applies four adjustments (`chunk-gsedmfsp.js`): `NO_COLOR` sets level 0 when `FORCE_COLOR` is unset; `TERM_PROGRAM=vscode` raises level 2 to 3; a `TERM` of `alacritty`, `contour`, `foot`, `ghostty`, `rio`, `wezterm`, `xterm-ghostty` or `xterm-kitty` raises a lower level to 3 when `FORCE_COLOR` is unset; and `TMUX` or `STY` lowers level 3 to 2 unless the tmux true-colour variable is set. On Windows the library's own detection may already give level 3, so the recording shows which variables change anything there. Strikethrough is drawn when the force variable is set or the terminal is one the comparator knows (`chunk-8ztk2q1k.js`, which includes `WT_SESSION`). The comparator's own variables are `CLAUDE_CODE_TMUX_TRUECOLOR` and `CLAUDE_CODE_FORCE_STRIKETHROUGH`. Ryuzi reads them as `RYUZI_TMUX_TRUECOLOR` and `RYUZI_FORCE_STRIKETHROUGH` and never as the `CLAUDE_CODE_` names (ADR 0004). The other variables keep their names, because they are not the product's. A recording sets the comparator's name, and Ryuzi's test sets Ryuzi's name. Spec: f02-terminal-interaction R5.

## Interfaces

Consumes (exists at this ticket's base):
- The seven built-in themes and their palettes, `auto` following `COLORFGBG`, as ticket 17 draws them at the highest colour level. (from 17)
- The cell styles of the frame, as the harness snapshot's `styles` member records them (existing, `tools/conpty-capture/`).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's colour levels are recorded as a fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures, with the harness `styles` kept. Each launch is a seeded profile with the theme `dark` and shows the same frame: a reply with a heading, bold text, inline code, `~~struck~~` text and a fenced code block, then a tool call row with its result, then a diff row pair. The harness's default environment holds `NO_COLOR=1` and `WT_SESSION`. The launches change it: (a) `NO_COLOR=1` alone, and with `NO_COLOR` unset; (b) `NO_COLOR=1` with `FORCE_COLOR` set to `0`, `1`, `2`, `3`, `true`, `false` and the empty string, and `FORCE_COLOR=2` alone; (c) with `NO_COLOR` unset, `COLORTERM` set to `truecolor`, to `24bit` and unset, each with `FORCE_COLOR` unset and with `FORCE_COLOR=1`; (d) with `FORCE_COLOR=2`, `TERM_PROGRAM=vscode`; (e) with `NO_COLOR` unset, `TERM` set to `alacritty` and to `xterm-kitty`, each with `FORCE_COLOR` unset and with `FORCE_COLOR=1`; (f) with `FORCE_COLOR=3`, `TMUX` set, `STY` set, and `TMUX` set together with `CLAUDE_CODE_TMUX_TRUECOLOR=1`; (g) with `WT_SESSION` unset, the strikethrough row under `TERM_PROGRAM=Apple_Terminal`, under `TERM=linux`, under `CLAUDE_CODE_FORCE_STRIKETHROUGH=1`, and with none of them. Verify: manual: the fixture exists at 120x40, which is the only size the measuring harness gives; its `conditions` name the pinned build and the steps; the pull request names the recording steps and the build.
- [ ] AC2 Given each launch of (a) to (f) of AC1's fixture, when Ryuzi is started with the same variables (the product's two under their Ryuzi names), then the foreground and background colours of every cell of its frame equal the fixture's: truecolor values at level 3, the 256-colour palette index at level 2, the 16-colour code at level 1, and no colour at level 0. The test states the level each launch reached. A variable whose launches differ from the launch without it in no cell is read and changes nothing, and the test states it. Verify: a test at the AS2 seam at 120x40.
- [ ] AC3 Given each launch of (g), then the strikethrough attribute of the struck text equals the fixture's. Verify: a test at the AS2 seam at 120x40.
- [ ] AC4 Given `theme` is `auto` and `COLORFGBG` is set, then the dark or light palette drawn is the one ticket 17's test checks for the same `COLORFGBG` values. This ticket adds no second comparison of it. Verify: the ledger row of R5 names ticket 17's test as one of its proofs.
- [ ] AC5 The ledger row of R5 in `ledger.md` has the state `delivered` with the tests of AC2 and AC3 and the test of AC4 as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The harness snapshot's `styles` member gives the cell styles. The new recording is at 120x40, so Ryuzi's tests for this ticket run at 120x40.

## Edge cases to pin

- The picker's code-diff preview is coloured even with `NO_COLOR=1` (`first-run-120x40.json`, `launches[0].steps[0].expect.regions`). The recording shows whether a level of 0 also leaves it coloured, and the test follows it.
- `NO_COLOR` is ignored when `FORCE_COLOR` is set to any value, the empty string included, if the recording confirms it.

## Scope

Owns: theme/colour-support.
Touches shared: the frame's colours, which ticket 17 draws at the highest level.
Out of scope: the picker, custom themes and highlighting (17, 18). The comparator's colour library also reads the arguments `--color` and `--no-color`, which R5 does not name, so this ticket neither records nor builds them.

## Hints (may be stale)

The comparator's level adjustments are in `chunk-gsedmfsp.js` (`function V` for `NO_COLOR`, `D` for vscode, `z` for the terminal names, `H` for tmux), its strikethrough test is `function eOr` in `chunk-8ztk2q1k.js`, and the conversion of a truecolor value to 256 and 16 colours is `function y` in `chunk-gsedmfsp.js`.

## Open questions

None.
