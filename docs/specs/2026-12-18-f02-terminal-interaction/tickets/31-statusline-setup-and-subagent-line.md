---
id: f02-terminal-interaction/31
type: story
title: "/statusline sets up the status line and subagentStatusLine draws a line for each sub-agent"
status: ready-for-agent
blocked_by: [30]
covers: [R28, R29]
areas: [statusline/setup-and-subagent]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: /statusline sets up the status line and subagentStatusLine draws a line for each sub-agent

## Outcome

`/statusline` sets up the status line from the user's shell prompt through a delegated setup that edits the user settings. `subagentStatusLine` draws a custom status line for each sub-agent row of the agent panel. Demo path: Run `/statusline`, and set `subagentStatusLine` with a sub-agent in the agent panel.

## Why

R28 is unmeasured: nothing records the setup that `/statusline` starts; Ryuzi lists it and does nothing on Enter. R29 is unmeasured: nothing records `subagentStatusLine`, and Ryuzi has none. The delegated setup runs a sub-agent, which F12 owns. Spec: f02-terminal-interaction R28, R29.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 30 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R28, R29 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R28: `/statusline` sets up the status line from the user's shell prompt through a delegated setup that edits the user settings. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 R29: `subagentStatusLine` draws a custom status line for each sub-agent row of the agent panel. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R28, R29 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: statusline/setup-and-subagent.
Touches shared: none.
Out of scope: The status line itself (30) and the agent panel (F12).

## Open questions

None.
