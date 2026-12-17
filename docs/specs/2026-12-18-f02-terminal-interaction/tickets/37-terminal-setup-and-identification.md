---
id: f02-terminal-interaction/37
type: story
title: "/terminal-setup installs the newline binding and the terminal is identified"
status: ready-for-agent
blocked_by: []
covers: [R63, R64]
areas: [terminal/setup-and-identification]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: /terminal-setup installs the newline binding and the terminal is identified

## Outcome

`/terminal-setup` installs the terminal's newline key binding and the related terminal settings, with the terminal's own wording. The terminal is identified from its environment variables, which choose its key encodings, colours, images and notification channel. Demo path: Run `/terminal-setup` in each supported terminal and see its settings change.

## Why

R63 is unmeasured: nothing records `/terminal-setup`; Ryuzi lists it and does nothing on Enter. R64 is unmeasured: nothing records how the terminal variables change the screen, and Ryuzi reads none of them. Spec: f02-terminal-interaction R63, R64.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R63, R64 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R63: `/terminal-setup` installs the terminal's newline key binding and the related terminal settings, with the terminal's own wording. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 R64: The terminal is identified from its environment variables, which choose its key encodings, colours, images and notification channel. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R63, R64 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: terminal/setup-and-identification.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
