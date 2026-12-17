---
id: f07-context-and-memory/19
type: story
title: "The prompt caching switches remove every cache marker"
status: ready-for-agent
blocked_by: [18]
covers: [R29]
areas: [context/cache-markers]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: The prompt caching switches remove every cache marker

## Outcome

The general prompt caching switch and one per Model family remove every cache marker and send the environment message as a plain string. Demo path: set a switch and read the request.

## Why

Ryuzi offers no switch that turns prompt caching off. Spec: f07-context-and-memory R29.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The marker placement of the request (from 18)
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/context/cache-family-switches-print.json`, when each of its sixteen cases runs, then the request carries markers or none as recorded and the environment message is a plain string where recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given a Model of another family, when only its family switch is set, then the markers go only for that family, as recorded. Verify: the same test.
- [ ] AC3 The ledger row of R29 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/cache-markers.
Touches shared: none.
Out of scope: the lifetime of the cache (20).

## Hints (may be stale)

The names of the switches follow the namespace rule of ADR 0004; Ryuzi's own names are left to the builder (spec, Left to the builder).

## Open questions

None.
