---
id: f02-terminal-interaction/06
type: story
title: "The composer clears the draft and matches its editing and paste recordings"
status: ready-for-agent
blocked_by: [03]
covers: [R41, R42, R48]
areas: [composer/editing-and-clearing]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The composer clears the draft and matches its editing and paste recordings

## Outcome

The composer edits a multiline draft: Enter submits, Ctrl+J, backslash and Enter, and Alt+Enter insert a newline, and the readline keys move and delete by character, word and line. A long paste becomes a numbered `[Pasted text #N +M lines]` placeholder past the threshold, with its hint, its expansion on a second paste and its edges, and a shorter paste is inserted whole. Ctrl+L clears the draft, Esc twice clears it into the history, and Cmd+K clears the screen. Demo path: Type a draft, press Ctrl+L, Cmd+K and Esc twice, and paste more than 800 characters, and compare each with its recording.

## Why

R41 is partial: `tests/fixtures/terminal/composer-newlines-and-escape-120x40.json` and `tests/fixtures/terminal/composer-keys-queued-classic-120x40.json` are compared by no test. R42 is partial: `tests/fixtures/terminal/paste-hint-clear-classic-120x40.json` is compared by no test. R48 is partial: Ctrl+L and Cmd+K are not built, and `tests/fixtures/terminal/draft-escape-120x40.json` is compared by no test. Spec: f02-terminal-interaction R41, R42, R48.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 03 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R41: The composer edits a multiline draft: Enter submits, Ctrl+J, backslash and Enter, and Alt+Enter insert a newline, and the readline keys move and delete by character, word and line. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 R42: A long paste becomes a numbered `[Pasted text #N +M lines]` placeholder past the threshold, with its hint, its expansion on a second paste and its edges, and a shorter paste is inserted whole. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC3 R48: Ctrl+L clears the draft, Esc twice clears it into the history, and Cmd+K clears the screen. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R41, R42, R48 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: composer/editing-and-clearing.
Touches shared: none.
Out of scope: The history search, stash and undo (07).

## Hints (may be stale)

Ctrl+L and Cmd+K are actions of the Chat context.

## Open questions

None.
