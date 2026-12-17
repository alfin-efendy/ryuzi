---
id: f12-background-and-delegated-work/29
type: story
title: "Coordinator mode hands work to workers"
status: ready-for-agent
blocked_by: [09]
covers: [R65]
areas: [agent-coordinator]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: Coordinator mode hands work to workers

## Outcome

R65 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: set CLAUDE_CODE_COORDINATOR_MODE and read the tools and the system prompt of the main request.

## Why

The open work of R65. Spec: f12-background-and-delegated-work R65.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R65 name (existing).
- `ledger rows R18, R19 of the family are delivered` (from 09)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R65 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R65 holds in Ryuzi: Coordinator mode (`CLAUDE_CODE_COORDINATOR_MODE`) makes the main conversation hand work to workers, with the extra tools, skill guidance and Model inheritance its variables set. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 The ledger rows of R65 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: agent-coordinator, and the state and proof of the ledger rows of R65.
Touches shared: none.
Out of scope: observer agents (28).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
