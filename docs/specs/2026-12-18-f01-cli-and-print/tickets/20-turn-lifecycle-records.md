---
id: f01-cli-and-print/20
type: story
title: "Print writes the Turn lifecycle records"
status: ready-for-agent
blocked_by: []
covers: [R36]
areas: [stream/turn-records]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: Print writes the Turn lifecycle records

## Outcome

The Turn lifecycle writes `system/turn_starting`, `turn_began_before_init`, `turn_duration`, `turn_preempted`, `turn_handoff_available`, `post_turn_summary`, `ready_idle`, `away_summary` and `worker_shutting_down` records to the stream. Ryuzi writes `turn_duration` to the Session journal only today. Demo path: run a Turn and read its `turn_duration` record on stdout.

## Why

No stream-json fixture records these records. Spec: f01-cli-and-print R36.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of the nine situations, in stream-json is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each situation occurs in Ryuzi, then a record of the recorded subtype equal in keys and order is written to stdout as a `system` record, for each of `turn_starting`, `turn_began_before_init`, `turn_duration`, `turn_preempted`, `turn_handoff_available`, `post_turn_summary`, `ready_idle`, `away_summary`, `worker_shutting_down`. Verify: a test per subtype at the executable seam compares its fixture.
- [ ] AC3 Given a Turn, then the journal still holds its `turn_duration` entry as before. Verify: the existing journal test still passes.
- [ ] AC4 The ledger row of R36 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: stream/turn-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: how a Turn runs, which belongs to F05.

## Open questions

None.
