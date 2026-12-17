---
id: f07-context-and-memory/21
type: story
title: "The Model change notice after a resume matches its recording"
status: ready-for-agent
blocked_by: []
covers: [R31]
areas: [context/model-attribution]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: The Model change notice after a resume matches its recording

## Outcome

A print run that continues a Session with another Model sends the recorded notice of the Model change in the next request's context. Demo path: run `-p`, then `-p -c --model <other>`, and read the second request.

## Why

No test compares Ryuzi with the fixture. Spec: f07-context-and-memory R31.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/context/resume-model-attribution-print.json`, when the three recorded launches run, then the second and third requests carry the notice, or none, as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 The ledger row of R31 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/model-attribution.
Touches shared: none.
Out of scope: choosing the Model (F04).

## Open questions

None.
