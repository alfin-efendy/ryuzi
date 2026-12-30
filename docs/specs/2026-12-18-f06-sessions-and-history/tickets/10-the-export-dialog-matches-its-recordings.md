---
id: f06-sessions-and-history/10
type: story
title: "The export dialog matches its recordings"
status: ready-for-agent
blocked_by: []
covers: [R19]
areas: [sessions/export-dialog]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: The export dialog matches its recordings

## Outcome

`/export` equals the recordings for an empty file name and for a long command row that wraps, and its clipboard choice hands the clipboard the same text a file export writes. Demo path: run `/export`, press Enter on an empty name, and compare with the fixtures.

## Why

Enter on an empty file name, the wrapped command row and what the clipboard choice copies are compared by no test. The copy path and its notice are F13's, not this ticket's. R19 deviates by ADR 0027. Spec: f06-sessions-and-history R19.

## Interfaces

Consumes (exists at this ticket's base):
- `tests/fixtures/sessions/export-dialog-empty-filename-120x40.json`, `tests/fixtures/sessions/export-wrap-and-wire-120x40.json` and `tests/fixtures/sessions/export-dialog-and-paths-120x40.json`, recorded on the reference build 2.1.337 (existing).
- The dialog in `apps/cli/src/adapters/input/tui/export.rs` and its callers in `apps/cli/src/adapters/input/tui/shell.rs` (`export_to`, `export_clipboard`), which already take their text from `export_content` (existing).
- The tests of `/export` in `apps/cli/tests/terminal_sessions.rs` (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the dialog opened after one answered Turn, `Save to file` chosen and the default file name cleared, when Enter is pressed on the empty name, then the dialog stays on the `File name` stage, the row `  ✘ File name is required` is added on row 37, the dialog rows move up by one, no file is written and no request is sent. Verify: a test at the shell seam compares `tests/fixtures/sessions/export-dialog-empty-filename-120x40.json`.
- [ ] AC2 Given `/export` with a 111-character file name under `sub/`, when it runs, then the command and its result wrap over rows 12 to 15 as recorded: `❯ /export` on row 12, row 14 filled to 120 cells with U+00A0 after the space that follows `⎿`, and the continuation on row 15 beginning with five spaces. The export file has 10 lines and holds neither the file name's marker nor the next prompt. Verify: a test at the shell seam compares `tests/fixtures/sessions/export-wrap-and-wire-120x40.json` for the rows and the file.
- [ ] AC3 Given the same Session, when the next prompt is sent, then the request holds none of the `/export` records (no caveat, no command, no result), unlike the recording, which sends them (ADR 0027, ADR 0013). Verify: a test at the shell seam compares the fixture's request for the next prompt with that one difference.
- [ ] AC4 Given the dialog's choice `Copy to clipboard`, when it is chosen, then the text handed to the copy path equals the text a file export of the same Session writes, with known credentials masked (ADR 0054), and the dialog closes with the notice that the copy path gives (f13/R3, ticket 02 of f13-host-handoff). Verify: a test at the shell seam captures the text given to the clipboard writer and compares it with the file export's bytes.
- [ ] AC5 The ledger row of R19 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider. The clipboard writer of AC4 is replaced by a test double that records the text it is given.

## Edge cases to pin

- The reference's recording never chose `Copy to clipboard` (`export-dialog-and-paths-120x40.json`, coverage). No test compares a clipboard recording; AC4 follows the source (chunk-6wm56x2x.js: both choices write the same `content`).
- The wrap rows are those of this path and this width only; the recording does not establish a general wrap threshold.
- After two Ctrl+C presses the reference's wait for exit did not match in the empty-name recording. The test ends the dialog with Esc instead.

## Scope

Owns: sessions/export-dialog.
Touches shared: none.
Out of scope: the clipboard's own paths and the notice they give (F13), the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
