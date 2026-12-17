---
id: f02-terminal-interaction/13
type: story
title: "The composer enters shell mode on a leading !"
status: ready-for-agent
blocked_by: [03]
covers: [R67]
areas: [composer/shell-mode]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: The composer enters shell mode on a leading !

## Outcome

In the composer, `!` at the start of the draft enters shell mode, with its own history and Tab completion, Esc restoring a running command as a draft, and Ctrl+B sending it to the background. Demo path: Type `!` at the start of the draft, run a command, press Esc to restore it as a draft and Ctrl+B to send it to the background.

## Why

R67 is measured: Ryuzi has no shell mode in the composer. The Bash execution the shell mode starts is F08's. Spec: f02-terminal-interaction R67.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 03 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R67: In the composer, `!` at the start of the draft enters shell mode, with its own history and Tab completion, Esc restoring a running command as a draft, and Ctrl+B sending it to the background. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R67 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: composer/shell-mode.
Touches shared: none.
Out of scope: The Bash tool (F08).

## Open questions

None.
