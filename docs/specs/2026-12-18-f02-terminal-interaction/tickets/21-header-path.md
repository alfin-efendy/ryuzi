---
id: f02-terminal-interaction/21
type: story
title: "The header path matches its recordings"
status: ready-for-agent
blocked_by: []
covers: [R10, R11]
areas: [screen/header]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: The header path matches its recordings

## Outcome

The header draws the mark, the product and version, the Model and the workspace path, cuts the path by grapheme and cell, wraps beside the mark below 40 columns, and hides the path when asked. The rows below a header path of combining marks stay where Ryuzi's frame puts them. Demo path: Start in a workspace with a long path, with a combining-mark path and with the hide-path variable set, in the classic and the fullscreen renderer, and compare the header with the recordings.

## Why

R10 is partial: `tests/fixtures/terminal/classic-header-path.json` is compared by no test, and the hide-path variable is not read. The comparator's variable is `CLAUDE_CODE_HIDE_CWD`, which Ryuzi reads as `RYUZI_HIDE_CWD` and never as the `CLAUDE_CODE_` name (ADR 0004). The comparator tests it by whether it is set to a non-empty text (`chunk-6qgx1e3y.js`: `r.CLAUDE_CODE_HIDE_CWD?"":...`), and no recording shows the header with the path hidden, so this ticket records it first. R11 is partial: `tests/fixtures/terminal/header-combining-footer-row-120x40.json` is compared by no test. R11 deviates under ADR 0051: on conhost Ryuzi keeps its absolute rows below a header of combining marks and does not reproduce rows 35 to 39 of `comb-long-fs`. The Windows Terminal comparison that ADR 0051 asks for is made at the certification (spec.md, the paragraph on rows that depend on conhost's cell counting), not by this ticket. Spec: f02-terminal-interaction R10, R11.

## Interfaces

Consumes (exists at this ticket's base):
- The header drawing and its path cut, `cut_path` in `apps/cli/src/adapters/input/tui/view.rs`, with the tests `header_paths_are_cut_by_grapheme_and_cell` and `a_path_wider_than_the_screen_in_the_dialog_and_the_header` in `apps/cli/tests/terminal_default_renderer.rs` and `below_40_columns_the_header_wraps_its_text_beside_the_logo` in `view.rs` (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's hidden path is recorded as a fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures, with the fullscreen and the classic renderer, from a seeded profile with a trusted workspace. The launches set `CLAUDE_CODE_HIDE_CWD` to `1`, to `0`, to `false`, to the empty string, and leave it unset. Each records the rows of the header and the rows below it (the effort notice, the composer frame and the footer) at the composer's first frame, and the drawn cursor. Verify: manual: the fixture exists at 120x40, which is the only size the measuring harness gives; its `conditions` name the pinned build and the steps; the pull request names the recording steps and the build.
- [ ] AC2 Given the launches of AC1's fixture, when Ryuzi is started with the same renderer and `RYUZI_HIDE_CWD` set to the same value, then its header rows, the rows below them and the drawn cursor equal the fixture's, and the path row is left blank or absent as the fixture shows. Verify: a test at the AS2 seam at 120x40.
- [ ] AC3 Given the classic renderer and a 170-character workspace path (`ws-` followed by 170 minus the parent's length of `p`), then the header, the rows below it and the footer equal `classic-header-path.json`, `expected.120x40` and `expected.80x24` at each size: the header is three rows (rows 0 to 2), the path is cut to `columns − 15` cells (its first `columns − 16` characters and `…`), and the header rows are the same 2.5 seconds later. Given a path that fits in `columns − 15` cells, then it is shown whole (`negativePath`). Verify: a test at the AS2 seam at 120x40 and at 80x24.
- [ ] AC4 Given the fullscreen renderer and the workspace `{probeDir}\{case}\{run}\ws-a` followed by 70 times `e` U+0301 (`comb-long-nf` with 70 times U+00E9), then the header row, rows 0 to 34 and rows 35 to 39 at the composer's first frame and 2.5 seconds later equal `header-combining-footer-row-120x40.json`, `expected.screen.comb-long-nf`: the path is cut to 105 cells in a 116-cell row, row 35 holds the effort notice, rows 36 and 38 are full rules, row 37 is `❯`, and row 39 reads `  ⏵⏵ auto mode on` and then `  ⏵⏵ auto mode on (shift+tab to cycle) · ← for agents`. Given the combining-mark path, then Ryuzi's rows 35 to 39 are the same rows, and not the displaced rows of `expected.screen.comb-long-fs`, as ADR 0051 decides for conhost. The test names ADR 0051 where it leaves out the displaced rows. Verify: a test at the AS2 seam at 120x40.
- [ ] AC5 The ledger rows of R10 and R11 in `ledger.md` have the state `delivered` with the tests of AC2 to AC4 as proof and no gap. The Windows Terminal comparison of ADR 0051 stays in that ADR and in the certification, and the ledger row of R11 cites ADR 0051. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The fixtures of R10 and R11 are at 120x40 and at 80x24 (`classic-header-path.json` only). The new recording is at 120x40, so Ryuzi's test for AC2 runs at 120x40.

## Edge cases to pin

- The hide-path variable takes its meaning from the recording, and the values `0` and `false` are recorded, because the comparator tests only whether the text is non-empty.
- A path wider than the header's cell is cut by cells, never in the middle of a grapheme (`header-emoji-and-combining-paths-120x40.json`, which `header_paths_are_cut_by_grapheme_and_cell` already compares).

## Scope

Owns: screen/header.
Touches shared: none.
Out of scope: the rows of other tickets of this set, and the Windows Terminal measurement of `comb-long-fs` and `comb-long-nf` (ADR 0051, the certification).

## Open questions

None.
