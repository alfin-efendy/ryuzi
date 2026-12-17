---
id: f12-background-and-delegated-work/10
type: story
title: "Sessions on one machine exchange messages"
status: ready-for-agent
blocked_by: [09]
covers: [R20]
areas: [session-messaging]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: Sessions on one machine exchange messages

## Outcome

R20 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: send a message from one Session to another on the same machine and read the inbound result.

## Why

The open work of R20. Spec: f12-background-and-delegated-work R20.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R20 name (existing).
- `ledger rows R18, R19 of the family are delivered` (from 09)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R20 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R20 holds in Ryuzi: Sessions on the same machine exchange messages (SendMessage to another Session, `notify_when_idle`), and `crossSessionInbound` accepts, holds or refuses inbound messages. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 The ledger rows of R20 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change.

## Scope

Owns: session-messaging, and the state and proof of the ledger rows of R20.
Touches shared: none.
Out of scope: Remote Control and cloud messages (deferred).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
