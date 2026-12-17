---
id: f02-terminal-interaction/08
type: story
title: "The draft is edited in the external editor and prefilled at launch"
status: ready-for-agent
blocked_by: []
covers: [R49, R51]
areas: [composer/editor-and-prefill]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: The draft is edited in the external editor and prefilled at launch

## Outcome

Ctrl+G edits the draft in the external editor that `VISUAL` or `EDITOR` names, and the newline hint names that editor as the reference names it. The text of F01's `--prefill` and `--prefill-b64` root options is put in the draft at launch without being submitted. Demo path: Press Ctrl+G with `VISUAL` set to a name of grapheme clusters, and launch with `--prefill` and `--prefill-b64`, and compare the draft and its hint with the recordings.

## Why

R49 is partial: the editor hint for grapheme clusters in `VISUAL` (`tests/fixtures/terminal/editor-hint-graphemes-120x40.json`) is compared by no test. R51 is unmeasured: nothing records `--prefill`, and Ryuzi does not fill the draft from it. The root options `--prefill` and `--prefill-b64` are F01's; this ticket only puts their text in the draft. Spec: f02-terminal-interaction R49, R51.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R51 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R49: Ctrl+G edits the draft in the external editor that `VISUAL` or `EDITOR` names, and the newline hint names that editor as the reference names it. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC3 R51: The text of F01's `--prefill` and `--prefill-b64` root options is put in the draft at launch without being submitted. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R49, R51 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: composer/editor-and-prefill.
Touches shared: none.
Out of scope: The root options' parsing (f01-cli-and-print).

## Open questions

None.
