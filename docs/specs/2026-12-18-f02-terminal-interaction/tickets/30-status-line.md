---
id: f02-terminal-interaction/30
type: story
title: "The status line runs its command and draws its output"
status: ready-for-agent
blocked_by: []
covers: [R27]
areas: [statusline/command]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: The status line runs its command and draws its output

## Outcome

The `statusLine` command runs with the Session's JSON on stdin and its output is drawn below the composer, with its padding, its refresh interval and the option to hide the Vim mode indicator. Demo path: Set `statusLine` to a command and see its output below the composer.

## Why

R27 is unmeasured: nothing records a configured status line, and Ryuzi runs none. Spec: f02-terminal-interaction R27.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- What ticket 31 builds on, as this ticket's acceptance criteria state it.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R27 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R27: The `statusLine` command runs with the Session's JSON on stdin and its output is drawn below the composer, with its padding, its refresh interval and the option to hide the Vim mode indicator. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 The ledger row of R27 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: statusline/command.
Touches shared: none.
Out of scope: /statusline (31).

## Open questions

None.
