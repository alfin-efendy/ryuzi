---
id: f07-context-and-memory/27
type: story
title: "precomputeCompactionEnabled prepares the summary in the background"
status: ready-for-agent
blocked_by: [24]
covers: [R40]
areas: [compaction/precompute]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: precomputeCompactionEnabled prepares the summary in the background

## Outcome

With automatic compaction on, `precomputeCompactionEnabled` prepares the summary in the background before it is needed. Demo path: set the key and watch the summary request come before the window fills.

## Why

Nothing records the background summary, and Ryuzi has none. Spec: f07-context-and-memory R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- Automatic compaction and its window (from 24)
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when `precomputeCompactionEnabled` is true and false with automatic compaction on, in print mode, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/precompute-compaction-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same Turns, then the background request is sent at the recorded point and its summary is used when the window fills. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R40 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: compaction/precompute.
Touches shared: none.
Out of scope: the host's precompute start (the deferred row of 32).

## Open questions

None.
