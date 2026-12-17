---
id: f12-background-and-delegated-work/11
type: story
title: "/subtask, /agents and /tasks in the shell"
status: ready-for-agent
blocked_by: [03, 07]
covers: [R25, R26, R32]
areas: [tui-agent-commands]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: /subtask, /agents and /tasks in the shell

## Outcome

R25, R26, R32 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: run /subtask, /agents and /tasks in the shell.

## Why

The open work of R25, R26, R32. Spec: f12-background-and-delegated-work R25, R26, R32.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R25, R26, R32 name (existing).
- `ledger rows R10, R11 of the family are delivered` (from 03)
- `ledger rows R4, R5, R7 of the family are delivered` (from 07)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R25, R26, R32 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R25 holds in Ryuzi: `/subtask <task>` sends a sub-agent off with the full context, and its result comes back to the conversation. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 R26 holds in Ryuzi: `/agents` prints the notice that the command was removed and returns to the composer, with no request. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against `tests/fixtures/background/agents-command-with-project-agent-120x40.json`.
- [ ] AC3 R32 holds in Ryuzi: `/tasks` (alias `/bashes`) opens the background work of the Session, shells and sub-agents, as a detail for one running item or as the `Background` list. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against `tests/fixtures/background/subagent-tasks-120x40.json`.
- [ ] AC4 The ledger rows of R25, R26, R32 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS2 test on conhost (ADR 0001), which compares the screen.

## Scope

Owns: tui-agent-commands, and the state and proof of the ledger rows of R25, R26, R32.
Touches shared: none.
Out of scope: the footer and the shell list, which exist.

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/agents-command-with-project-agent-120x40.json`, `tests/fixtures/background/subagent-tasks-120x40.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
