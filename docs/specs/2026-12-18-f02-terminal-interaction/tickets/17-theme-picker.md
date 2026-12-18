---
id: f02-terminal-interaction/17
type: story
title: "The theme picker previews, saves and restores a theme"
status: ready-for-agent
blocked_by: []
covers: [R2]
areas: [theme/picker]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: The theme picker previews, saves and restores a theme

## Outcome

`/theme` and the `theme` setting choose one of the built-in themes (auto, dark, light, their colorblind-friendly and ANSI forms) in a picker that previews the choice, saves it on Enter and restores the prior theme on Esc. Demo path: Run `/theme`, move the highlight over a theme and see the preview change, press Enter and see the setting saved, then run `/theme` again, move the highlight and press Esc and see the saved theme restored.

## Why

R2 is measured: Ryuzi has no theme, lists `/theme` and does nothing on Enter, and does not read the `theme` setting. The fixtures record the picker's rows and its Esc, but only the themes Auto and the next highlight, and no colours (every earlier recording ran with `NO_COLOR=1`). This ticket records the colours and the Enter first. The comparator's `auto` also follows the terminal's answer to a background colour query, which conhost does not give, so that part is not recorded. Spec: f02-terminal-interaction R2.

## Interfaces

Consumes (exists at this ticket's base):
- The `theme` key in the user settings file, which Ryuzi keeps in place and does not read (existing, `crates/ryuzi-engine/src/adapters/output/settings.rs`).
- The command `/theme`, listed and inert (existing, `crates/ryuzi-engine/src/domain/command.rs`).
Produces (exact, because tickets 18, 19 and 20 build on it):
- The seven built-in themes `auto`, `dark`, `light`, `dark-daltonized`, `light-daltonized`, `dark-ansi` and `light-ansi`, saved as the value of the key `theme` of the user settings file and labelled `Auto (match terminal)`, `Dark mode`, `Light mode`, `Dark mode (colorblind-friendly)`, `Light mode (colorblind-friendly)`, `Dark mode (ANSI colors only)` and `Light mode (ANSI colors only)`.
- `auto` is the dark theme or the light theme from `COLORFGBG`, and the dark theme when `COLORFGBG` is unset or invalid.
- The theme picker of `/theme`, which previews the highlighted theme, saves it on Enter and restores the saved theme on Esc.

## Acceptance criteria

- [ ] AC1 The reference's themes are recorded as a fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures, with `NO_COLOR` unset and the harness `styles` kept for each snapshot. For each of the seven themes: the rows 18 to 39 of `/theme` with the highlight on it, with the cell styles of the preview rows (rows 31 to 36); then Enter, and the rows, the `theme` value in `settings.json` and the history file after it; then the cell styles of the header, the composer frame, the footer, one reply row and one tool call row with its result row under that theme. Also for `auto`: the first frame with `COLORFGBG` set to `15;0`, `0;15`, `0;7` and `0;8`, and with it unset and set to `x`. Also: `/theme`, a move of the highlight, and Esc, with the cell styles after Esc. Verify: manual: the fixture exists at 120x40, which is the only size the measuring harness gives; its `conditions` name the pinned build and the steps; the pull request names the recording steps and the build.
- [ ] AC2 Given each highlight of AC1's fixture, when Ryuzi runs `/theme` with the same keys, then its rows and cell styles equal the fixture's, among them the rows of `esc-in-pickers-120x40.json`, `expected.theme.picker` (`Theme`, the seven labels with `❯` on the highlighted one and `✔` on the current one, the row `New custom theme…`, the line `Syntax theme: Monokai Extended (ctrl+t to disable)`, and the footer `↑/↓ to navigate · Enter to select · Esc to cancel`). The row `New custom theme…` and the syntax line are drawn here and their keys are ticket 18's. Verify: a test at the AS2 seam at 120x40.
- [ ] AC3 Given a highlight and Enter, then `settings.json` holds `"theme"` with the value the fixture shows, the rows and cell styles of the header, the composer frame, the footer, a reply row and a tool call row equal the fixture's, and nothing else in `settings.json` changes. Given a launch with `"theme"` set to each value in the user settings, then the same rows and styles show. Verify: a test at the AS2 seam at 120x40 and a test of `settings.json` at AS4 through the profile after exit.
- [ ] AC4 Given a highlight moved and Esc, then the picker closes with no transcript row and no Provider request, the rows and cell styles equal the fixture's after Esc, `settings.json` keeps its previous `theme`, and the history file holds `/theme` (`esc-in-pickers-120x40.json`, `expected.theme.esc`). Verify: a test at the AS2 seam at 120x40 and a test of `settings.json` and the history file at AS4.
- [ ] AC5 Given `theme` is `auto`, when `COLORFGBG` ends in a number from 0 to 6 or in 8, then the dark theme's styles show, when it ends in another number from 0 to 15, then the light theme's styles show, and when it is unset, empty or not such a number, then the dark theme's styles show. Verify: a test at the AS2 seam at 120x40 against AC1's `auto` launches.
- [ ] AC6 The ledger row of R2 in `ledger.md` has the state `delivered` with the tests of AC2 to AC5 as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The harness snapshot's `styles` member gives the cell styles. `settings.json` and the history file are also observed at AS4, through the profile after exit. The new recording is at 120x40, so Ryuzi's tests for this ticket run at 120x40. Conhost gives no answer to a query of the terminal's background colour, so no recording shows `auto` following such an answer.

## Edge cases to pin

- The check mark stays on the current theme while the highlight moves (`first-run-120x40.json`, step `Down`).
- The value `custom:<slug>` in `theme` is read and kept, and its picker row and editing are ticket 18's.

## Scope

Owns: theme/picker.
Touches shared: the frame's colours, which ticket 20 changes after this one.
Out of scope: custom themes and the highlighting toggle (18), the first-run screens and the first-run layout of the picker (19), and the colour levels and the colour variables other than `COLORFGBG` (20).

## Hints (may be stale)

The comparator's picker is in `chunk-k4y2synw.js`, its theme palettes are behind `cce` in `chunk-mh0vbgqm.js` and `chunk-c0wv88q0.js`, and its `COLORFGBG` rule is `function i` in `chunk-mh0vbgqm.js`. The comparator reads the terminal's answer to a background colour query before `COLORFGBG`.

## Open questions

None.
