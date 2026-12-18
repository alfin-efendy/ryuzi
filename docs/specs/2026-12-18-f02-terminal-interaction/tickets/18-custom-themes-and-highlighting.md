---
id: f02-terminal-interaction/18
type: story
title: "Custom themes and the highlighting toggle work"
status: ready-for-agent
blocked_by: [17]
covers: [R3, R4]
areas: [theme/custom-and-highlighting]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: Custom themes and the highlighting toggle work

## Outcome

A custom theme, `custom:<slug>`, is created and edited from the theme picker (Ctrl+E) and saved in the profile's themes folder. Code blocks and diffs are syntax highlighted, and highlighting is turned off by Ctrl+T in the theme picker, the `syntaxHighlightingDisabled` setting or the syntax-highlight environment variable. Demo path: Press Ctrl+E in the theme picker to create a custom theme and choose it, see a code block highlighted in a reply, and press Ctrl+T in the picker to turn highlighting off.

## Why

R3 is unmeasured: nothing records custom themes, and Ryuzi has none. R4 is unmeasured: nothing records the highlighting toggles; Ryuzi has no Ctrl+T in a theme picker and reads neither the setting nor the variable. The comparator's variable is `CLAUDE_CODE_SYNTAX_HIGHLIGHT`, which Ryuzi reads as `RYUZI_SYNTAX_HIGHLIGHT` and never as the `CLAUDE_CODE_` name (ADR 0004). Where the picker shows the variable's name, it shows Ryuzi's name. A recording sets the comparator's name, and Ryuzi's test sets Ryuzi's name. Spec: f02-terminal-interaction R3, R4.

## Interfaces

Consumes (exists at this ticket's base):
- The seven built-in themes `auto`, `dark`, `light`, `dark-daltonized`, `light-daltonized`, `dark-ansi` and `light-ansi`, saved as the value of the key `theme` of the user settings file and labelled `Auto (match terminal)`, `Dark mode`, `Light mode`, `Dark mode (colorblind-friendly)`, `Light mode (colorblind-friendly)`, `Dark mode (ANSI colors only)` and `Light mode (ANSI colors only)`. (from 17)
- The theme picker of `/theme`, which previews the highlighted theme, saves it on Enter and restores the saved theme on Esc. (from 17)
- Rendered Markdown code blocks and the diff rows of the Edit and Write tools (existing, `apps/cli/src/adapters/input/tui/markdown.rs` and the conversation rows).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's custom themes and highlighting are recorded as a fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures, with `NO_COLOR` unset and the harness `styles` kept. (a) In `/theme`, the highlight on `New custom theme…` and Enter: the rows of the name step, then a typed name `my-theme` and Enter, then the rows of the colours step, one colour edited and saved; then the rows after the save, the content of the new file in the themes folder, and the `theme` value in `settings.json`. (b) Ctrl+E on the saved custom theme's row, and on a built-in theme's row: the rows. (c) A themes folder that also holds a file with invalid JSON and a file larger than 256 KB: the picker's rows. (d) Ctrl+T in the picker: the syntax line before and after, and `syntaxHighlightingDisabled` in `settings.json` after. (e) `CLAUDE_CODE_SYNTAX_HIGHLIGHT` set to `false`: the syntax line, and Ctrl+T. (f) A reply with one fenced code block for each of the languages `rust`, `typescript`, `javascript`, `python`, `json`, `bash`, `markdown`, `yaml`, `toml`, `html`, `css` and `go`, and an Edit tool result whose diff is in a `.rs`, a `.ts` and a `.py` file, each under the themes `dark`, `light`, `dark-ansi` and a custom theme, and with highlighting off, with the cell styles of the code and diff rows. Verify: manual: the fixture exists at 120x40, which is the only size the measuring harness gives; its `conditions` name the pinned build and the steps; the pull request names the recording steps and the build.
- [ ] AC2 Given the cases (a) to (c) of AC1's fixture, when Ryuzi is driven with the same keys, then its rows equal the fixture's, the new file in the profile's themes folder (`<profile>/themes/<slug>.json`, the profile being `~/.ryuzi/` or `RYUZI_CONFIG_DIR`) parses to the same `name`, `base` and `overrides` as the fixture's, the `theme` value is `custom:<slug>`, and the file and the invalid and oversized files are read and skipped as the fixture shows. Where a row shows the themes folder's path, it shows Ryuzi's path. Verify: a test at the AS2 seam at 120x40 and a test of the files at AS4 through the profile after exit.
- [ ] AC3 Given the cases (d) and (e) of AC1's fixture, when Ryuzi is driven with the same keys, then the syntax line, the `syntaxHighlightingDisabled` value in `settings.json` and the response of Ctrl+T equal the fixture's, with the variable named `RYUZI_SYNTAX_HIGHLIGHT` where the comparator's row names `CLAUDE_CODE_SYNTAX_HIGHLIGHT`. Given `syntaxHighlightingDisabled` set to true in the settings and no key pressed, then code blocks and diffs are drawn without highlight styles. Verify: a test at the AS2 seam at 120x40 and a test of `settings.json` at AS4.
- [ ] AC4 Given case (f) of AC1's fixture, when Ryuzi draws the same replies and diffs under the same themes, then the cell styles of every code and diff row equal the fixture's, and with highlighting off they carry no highlight style. Verify: a test at the AS2 seam at 120x40.
- [ ] AC5 The ledger rows of R3 and R4 in `ledger.md` have the state `delivered` with the tests of AC2 to AC4 as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The harness snapshot's `styles` member gives the cell styles. `settings.json` and the themes folder are also observed at AS4, through the profile after exit. The new recording is at 120x40, so Ryuzi's tests for this ticket run at 120x40.

## Edge cases to pin

- A theme file larger than 256 KB (262144 bytes) is skipped with a warning in the log, and so is a file whose JSON is invalid (`chunk-c0wv88q0.js`).
- An override whose key the base theme has not, or whose value is not a colour, is dropped when the file is read.

## Scope

Owns: theme/custom-and-highlighting.
Touches shared: the theme picker's rows and keys, which ticket 17 builds and this ticket extends.
Out of scope: themes that plugins provide, the colour levels (20), and the languages outside AC1's list.

## Hints (may be stale)

The comparator's picker is `chunk-k4y2synw.js`, its editor `chunk-yrrzxwd3.js`, its theme files `chunk-c0wv88q0.js`, and its token colours and highlight themes `chunk-h3v5g6aa.js` (`Monokai Extended` for the dark themes, `GitHub` for the light ones, `ansi` for the ANSI ones).

## Open questions

None.
