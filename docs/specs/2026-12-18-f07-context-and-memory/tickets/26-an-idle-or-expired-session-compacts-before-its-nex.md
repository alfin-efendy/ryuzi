---
id: f07-context-and-memory/26
type: story
title: "An idle or expired Session compacts before its next message"
status: ready-for-agent
blocked_by: [24]
covers: [R39]
areas: [compaction/idle]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: An idle or expired Session compacts before its next message

## Outcome

A long conversation is compacted while the Session is idle, or before the first message of a resume whose prompt cache expired, unless `idleCompaction` is false. Demo path: leave a long Session idle and read the summary request.

## Why

Nothing records idle compaction, and Ryuzi has none. Spec: f07-context-and-memory R39.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The summary request of automatic compaction (from 24)
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when a long Session is idle, and a resume comes after its cache expired, with `idleCompaction` true and false, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/idle-compaction-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then each summary request is sent or not as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R39 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: compaction/idle.
Touches shared: none.
Out of scope: automatic compaction (24).

## Open questions

None.
