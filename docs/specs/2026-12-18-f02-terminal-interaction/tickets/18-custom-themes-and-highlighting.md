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

A custom theme, `custom:<slug>`, is created and edited from the theme picker (Ctrl+E) and saved in the profile's themes folder. Code blocks and diffs are syntax highlighted, and highlighting is turned off by Ctrl+T in the theme picker, the `syntaxHighlightingDisabled` setting or the syntax-highlight environment variable. Demo path: Press Ctrl+E in the theme picker to create a custom theme, and press Ctrl+T to turn off highlighting.

## Why

R3 is unmeasured: nothing records custom themes, and Ryuzi has none. R4 is unmeasured: nothing records the highlighting toggles; Ryuzi has no Ctrl+T in a theme picker and reads neither the setting nor the variable. Spec: f02-terminal-interaction R3, R4.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 17 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R3, R4 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R3: A custom theme, `custom:<slug>`, is created and edited from the theme picker (Ctrl+E) and saved in the profile's themes folder. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 R4: Code blocks and diffs are syntax highlighted, and highlighting is turned off by Ctrl+T in the theme picker, the `syntaxHighlightingDisabled` setting or the syntax-highlight environment variable. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R3, R4 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: theme/custom-and-highlighting.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
