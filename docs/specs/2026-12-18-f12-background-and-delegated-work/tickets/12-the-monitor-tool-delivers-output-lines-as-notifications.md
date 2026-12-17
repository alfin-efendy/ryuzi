---
id: f12-background-and-delegated-work/12
type: story
title: "The Monitor tool delivers output lines as notifications"
status: ready-for-agent
blocked_by: []
covers: [R30]
areas: [background-monitor]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: The Monitor tool delivers output lines as notifications

## Outcome

R30 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: call Monitor on a command and read one notification per output line.

## Why

The open work of R30. Spec: f12-background-and-delegated-work R30.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R30 name (existing).
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R30 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R30 holds in Ryuzi: The Monitor tool runs a command or a WebSocket watch in the background, delivers each output line as a task notification, and ends at `timeout_ms` unless `persistent` is set. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against `tests/fixtures/background/bg-monitor-print.json; tests/fixtures/background/bg-monitor-tty-120x40.json`.
- [ ] AC2 The ledger rows of R30 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: background-monitor, and the state and proof of the ledger rows of R30.
Touches shared: none.
Out of scope: the Provider adapter mapping, which exists.

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/bg-monitor-print.json; tests/fixtures/background/bg-monitor-tty-120x40.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
