---
id: f12-background-and-delegated-work/02
type: story
title: "A background sub-agent launches, notifies and respects the limits"
status: ready-for-agent
blocked_by: [01]
covers: [R3, R6, R23]
areas: [agent-background]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: A background sub-agent launches, notifies and respects the limits

## Outcome

R3, R6, R23 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: launch an Agent call that does not set run_in_background to false in print mode and read the notification Turn that carries its result.

## Why

The open work of R3, R6, R23. Spec: f12-background-and-delegated-work R3, R6, R23.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R3, R6, R23 name (existing).
- `ledger rows R1 of the family are delivered` (from 01)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R3, R6, R23 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R3 holds in Ryuzi: A sub-agent launched without `run_in_background` false runs in the background: the call returns `Async agent launched successfully.` at once, a task notification brings its result to a later request, and the result counts it under `started_in_background`. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against `tests/fixtures/background/subagent-run-print.json`.
- [ ] AC2 R6 holds in Ryuzi: A sub-agent may launch a nested sub-agent up to the spawn depth limit (`CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH`); only the outer call shows in the main transcript, and the nested metadata records `parentAgentId` and `spawnDepth`. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against `tests/fixtures/background/nested-agents-120x40.json`.
- [ ] AC3 R23 holds in Ryuzi: At most `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS` sub-agents run at once (20 by default), and a background sub-agent that stalls beyond `CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS` is ended as recorded. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC4 The ledger rows of R3, R6, R23 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: agent-background, and the state and proof of the ledger rows of R3, R6, R23.
Touches shared: none.
Out of scope: the interactive rows (07) and the progress summaries (06).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/subagent-run-print.json`, `tests/fixtures/background/nested-agents-120x40.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
