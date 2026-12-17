---
id: f12-background-and-delegated-work/28
type: story
title: "Observer agents watch the Session"
status: ready-for-agent
blocked_by: [09]
covers: [R64]
areas: [agent-observers]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Observer agents watch the Session

## Outcome

R64 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: turn on CLAUDE_CODE_EXPERIMENTAL_OBSERVER_AGENTS and read what an observer receives.

## Why

The open work of R64. Spec: f12-background-and-delegated-work R64.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R64 name (existing).
- `ledger rows R18, R19 of the family are delivered` (from 09)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R64 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R64 holds in Ryuzi: Observer agents, turned on by `CLAUDE_CODE_EXPERIMENTAL_OBSERVER_AGENTS`, watch the Session and its sub-agents. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 The ledger rows of R64 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: agent-observers, and the state and proof of the ledger rows of R64.
Touches shared: none.
Out of scope: coordinator mode (29).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
