---
id: f02-terminal-interaction/25
type: story
title: "/focus and /brief toggle their views"
status: ready-for-agent
blocked_by: [03]
covers: [R18, R19]
areas: [screen/focus-and-brief]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: /focus and /brief toggle their views

## Outcome

`/focus` toggles the focus view, which shows only the prompt, a summary and the reply. When brief mode is on (F01's `--brief` root option or its variable), `/brief` and Ctrl+Shift+B toggle the brief-only view. Demo path: Run `/focus`, and with brief mode on run `/brief` and press Ctrl+Shift+B.

## Why

R18 is unmeasured: nothing records `/focus`; Ryuzi lists it and does nothing on Enter. R19 is unmeasured: nothing records `/brief` or Ctrl+Shift+B, and Ryuzi has neither. The root option `--brief` is F01's. Spec: f02-terminal-interaction R18, R19.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 03 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R18, R19 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R18: `/focus` toggles the focus view, which shows only the prompt, a summary and the reply. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 R19: When brief mode is on (F01's `--brief` root option or its variable), `/brief` and Ctrl+Shift+B toggle the brief-only view. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R18, R19 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: screen/focus-and-brief.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
