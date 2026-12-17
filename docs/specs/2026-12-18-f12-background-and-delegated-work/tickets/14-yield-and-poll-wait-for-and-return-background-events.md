---
id: f12-background-and-delegated-work/14
type: story
title: "Yield and Poll wait for and return background events"
status: ready-for-agent
blocked_by: []
covers: [R35]
areas: [background-yield-poll]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: Yield and Poll wait for and return background events

## Outcome

R35 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: call Yield while a background command runs and call Poll with queued events.

## Why

The open work of R35. Spec: f12-background-and-delegated-work R35.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R35 name (existing).
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R35 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R35 holds in Ryuzi: The Yield tool waits for the Session's background work and the Poll tool returns queued harness events, with the Poll variables (`CLAUDE_CODE_POLL_EVENTS`, `CLAUDE_CODE_POLL_EVENT_DECLARATIONS`, `CLAUDE_CODE_QUEUED_NOTIFICATIONS_BY_POLL`). Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 The ledger rows of R35 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: background-yield-poll, and the state and proof of the ledger rows of R35.
Touches shared: none.
Out of scope: MCP tasks (15).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
