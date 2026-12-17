---
id: f12-background-and-delegated-work/34
type: story
title: "ScheduleWakeup paces the dynamic /loop"
status: ready-for-agent
blocked_by: [33]
covers: [R74]
areas: [scheduling-loop]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: ScheduleWakeup paces the dynamic /loop

## Outcome

R74 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: run the dynamic /loop and read the scheduled tick, the no-op tick and the stop.

## Why

The open work of R74. Spec: f12-background-and-delegated-work R74.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R74 name (existing).
- `ledger rows R73 of the family are delivered` (from 33)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R74 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R74 holds in Ryuzi: ScheduleWakeup self-paces the dynamic `/loop`: it schedules the next tick, records a no-op tick, or stops the loop, under `CLAUDE_CODE_LOOP_KEEPALIVE` and `CLAUDE_CODE_LOOP_PERSISTENT`. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 The ledger rows of R74 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: scheduling-loop, and the state and proof of the ledger rows of R74.
Touches shared: none.
Out of scope: the Cron tools (33).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
