---
id: f02-terminal-interaction/26
type: story
title: "The fullscreen transcript scrolls by key and wheel"
status: draft               # waits for the answer to the open question on wheel input
blocked_by: [04]
covers: [R20, R21]
areas: [screen/scrolling]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: The fullscreen transcript scrolls by key and wheel

## Outcome

The fullscreen transcript scrolls by line, half page, page and to either end with the scroll keys and the mouse wheel, follows new output when `autoScrollEnabled` is on, and draws its top row as the reference does when an entry is cut there. The mouse wheel's speed is set by `/scroll-speed` and `RYUZI_SCROLL_SPEED`, and ramps while the wheel turns in quick succession when `wheelScrollAccelerationEnabled` is on. Demo path: Scroll with each scroll key and the wheel, run `/scroll-speed`, and compare the top row with the recordings.

## Why

R20 is partial: row 0 above a permission prompt when a one-row entry's last row is the top row; `tests/fixtures/terminal/scroll-hint-cells-120x40.json` and `tests/fixtures/terminal/scroll-hint-cells-80x24.json` are compared by no test; the Scroll context's other keys and `autoScrollEnabled` are not built. R21 is unmeasured: nothing records the wheel speed; Ryuzi lists `/scroll-speed` and does nothing on Enter. Spec: f02-terminal-interaction R20, R21.

## Interfaces

Consumes (exists at this ticket's base):
- The Transcript context's default keys for the actions `scroll:lineUp`, `scroll:lineDown`, `scroll:halfPageUp`, `scroll:halfPageDown`, `scroll:fullPageUp`, `scroll:fullPageDown`, `scroll:top` and `scroll:bottom` (from 04)
- The wheel input that counts notches (`native_wheel_counts_notches_and_ignores_movement` in `apps/cli/src/adapters/input/tui/terminal/reader.rs`) and the three rows per notch (existing)
Produces (exact, because 27 builds on it):
- The Scroll context of the action table, with `pageup` bound to `scroll:pageUp`, `pagedown` to `scroll:pageDown`, `wheelup` to `scroll:lineUp`, `wheeldown` to `scroll:lineDown`, `ctrl+home` to `scroll:top` and `ctrl+end` to `scroll:bottom`

## Acceptance criteria

- [ ] AC1 The reference's scroll keys of the Transcript context and `autoScrollEnabled` (true and false, with a reply that streams while the view is scrolled up) are recorded as a new fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures of that folder. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id of the run.
- [ ] AC2 The reference's wheel is recorded as a new fixture under `tests/fixtures/terminal/`: the rows moved by one notch and by a quick series of notches, with `wheelScrollAccelerationEnabled` true and false, with the reference's `CLAUDE_CODE_SCROLL_SPEED` unset and set to 1, 5, 0, `abc` and 30, and `/scroll-speed` run once. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id.
- [ ] AC3 R20: Given the recordings `tests/fixtures/terminal/scroll-hint-cells-120x40.json`, `tests/fixtures/terminal/scroll-hint-cells-80x24.json` and the AC1 fixture, then the keys and the wheel move the transcript by the rows they record, new output pulls the view to the bottom only when `autoScrollEnabled` is on, and the top row is drawn as recorded when an entry is cut there. Verify: a test at the AS2 seam compares the three fixtures at their own sizes.
- [ ] AC4 R21: Given the AC2 fixture, then one notch moves the recorded number of rows, a quick series ramps as recorded when `wheelScrollAccelerationEnabled` is on and does not when it is off, `RYUZI_SCROLL_SPEED` sets the speed as the recorded values show, and `/scroll-speed` draws and applies its choice as recorded. Verify: a test at the AS2 seam compares the AC2 fixture at 120x40.
- [ ] AC5 The ledger rows of R20 and R21 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, `make docs-index` was run and `index.md` is committed. Verify: read the rows, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Edge cases to pin

- `autoScrollEnabled` defaults to true and `wheelScrollAccelerationEnabled` to true. Each is read from the settings files first (highest source first), then from the profile's global state file when its value there differs from the default, then the default (chunk-7vx50zq4.js `kd`, chunk-48dbct1s.js defaults). Ryuzi's files are `~/.ryuzi/settings.json`, `.ryuzi/settings.json` and `~/.ryuzi.json` (ADR 0004, ADR 0005).
- The reference reads the speed variable with `parseFloat`: a value that is not a number or is not above 0 is ignored, and a value above 20 is cut to 20 (chunk-h49vmghb.js). The default is 3 rows per notch (chunk-h49vmghb.js: 1 when the terminal floods wheel events, 2 in a JetBrains terminal). The reference's variable is `CLAUDE_CODE_SCROLL_SPEED`; the recording sets that name and Ryuzi's test sets `RYUZI_SCROLL_SPEED` (ADR 0004).
- The reference ramps by a decay curve on Windows (chunk-7efwbsvy.js, `eio`, with the constants `c3e`, `Qso`, `d3e`, `Vso`, `Kso`, `Gso` and `$so`). Other platforms' curves are not in this ticket.
- `/scroll-speed` is enabled in the reference only on some terminals (chunk-apeq4vjx.js). The AC2 recording shows whether it is listed under the harness's terminal identity.

## Scope

Owns: screen/scrolling.
Touches shared: the Scroll context's entries of the action table (with 27).
Out of scope: the rows of other tickets of this set, text selection and its keys (27), and 80x24 comparisons that have no recording at that size.

## Hints (may be stale)

- The probe harness: `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` states its rules. The harness launches the reference at 120x40. `tools/conpty-capture/README.md` lists the step actions: there is no mouse step, only `raw` input bytes.
- Existing tests of these rows: `a_transcript_taller_than_the_screen_scrolls_the_header_away` and `a_panel_leaves_the_top_row_blank_when_only_one_row_of_an_entry_fits` in `apps/cli/src/adapters/input/tui/view.rs`.

## Open questions

- The harness has no mouse step, and no recording of the reference's mouse wheel exists (the fixtures `reply-rendering-120x40.json` and `scroll-hint-cells-120x40.json` list the wheel as not covered). Can a wheel notch reach the reference as an SGR mouse report sent by the `raw` step on conhost? Waiting for the answer of the orchestrator from a one-case probe, because AC2 needs it.
