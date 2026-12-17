---
id: f01-cli-and-print/19
type: story
title: "Print writes the context change records"
status: ready-for-agent
blocked_by: []
covers: [R35]
areas: [stream/context-records]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: Print writes the context change records

## Outcome

Context changes write `system/compact_boundary`, `instruction_size_warning`, `memory_recall`, `memory_saved`, `file_attachments_missing` and `file_snapshot` records to the stream. Ryuzi writes `compact_boundary` to the Session journal only today. Demo path: compact a Session in print mode and read the boundary record on stdout.

## Why

No stream-json fixture records these records. Spec: f01-cli-and-print R35.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of the six situations, in stream-json is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each situation occurs in Ryuzi, then a record of the recorded subtype equal in keys and order is written to stdout as a `system` record, for each of `compact_boundary`, `instruction_size_warning`, `memory_recall`, `memory_saved`, `file_attachments_missing`, `file_snapshot`. Verify: a test per subtype at the executable seam compares its fixture.
- [ ] AC3 Given a compaction, then the journal still holds its `compact_boundary` entry as before. Verify: the existing journal test still passes.
- [ ] AC4 The ledger row of R35 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: stream/context-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: how context is compacted or remembered, which belongs to F07.

## Open questions

None.
