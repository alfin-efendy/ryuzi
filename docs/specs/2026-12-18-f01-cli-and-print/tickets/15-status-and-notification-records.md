---
id: f01-cli-and-print/15
type: story
title: "Print writes the status and notification records"
status: ready-for-agent
blocked_by: []
covers: [R31]
areas: [stream/notice-records]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: Print writes the status and notification records

## Outcome

A notice writes `system/status` and `system/notification` records, beside the `informational` record Ryuzi already writes. Demo path: trigger a status change and a notification in a run and read the records.

## Why

Ryuzi writes no `system/status` or `system/notification` record. Spec: f01-cli-and-print R31.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a status change and a notification, in stream-json is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each situation occurs in Ryuzi, then a record of the recorded subtype equal in keys and order is written, for each of `status`, `notification`. Verify: a test per subtype at the executable seam compares its fixture.
- [ ] AC3 The ledger row of R31 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`. The existing test of the shown system message is a guard.

## Scope

Owns: stream/notice-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: what causes a notice, which belongs to the family of its subject.

## Hints (may be stale)

The existing test is in `apps/cli/tests/print/stop.rs`.

## Open questions

None.
