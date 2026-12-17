---
id: f02-terminal-interaction/11
type: story
title: "The draft is edited in Vim modes"
status: ready-for-agent
blocked_by: [03]
covers: [R50]
areas: [composer/vim-mode]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: The draft is edited in Vim modes

## Outcome

`editorMode` `vim` turns on Vim editing of the draft (NORMAL, INSERT and VISUAL modes, motions, operators and the mode indicator), with the INSERT-mode remaps of `vimInsertModeRemaps`. Demo path: Set `editorMode` to `vim`, press Esc, move with motions, apply an operator and read the mode indicator.

## Why

R50 is unmeasured: nothing records Vim mode, and Ryuzi has none. Spec: f02-terminal-interaction R50.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 03 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R50 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R50: `editorMode` `vim` turns on Vim editing of the draft (NORMAL, INSERT and VISUAL modes, motions, operators and the mode indicator), with the INSERT-mode remaps of `vimInsertModeRemaps`. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 The ledger row of R50 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: composer/vim-mode.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
