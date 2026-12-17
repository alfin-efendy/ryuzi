---
id: f07-context-and-memory/05
type: story
title: "claudeMdExcludes leaves out the instruction files it matches"
status: ready-for-agent
blocked_by: []
covers: [R8]
areas: [context/excludes]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: claudeMdExcludes leaves out the instruction files it matches

## Outcome

The `claudeMdExcludes` setting leaves out the user, project and local instruction files that match its globs or absolute paths. Demo path: set it in the project settings and read that the matching file is absent from the request.

## Why

Nothing records the key, and Ryuzi lists it in its key order only. Spec: f07-context-and-memory R8.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when `claudeMdExcludes` holds a glob and an absolute path in each settings source, in print mode, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/claude-md-excludes-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then each matching user, project and local file is absent from the instructions reminder and the others stay. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R8 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/excludes.
Touches shared: none.
Out of scope: the settings sources and their merge (F09).

## Hints (may be stale)

The key is already in Ryuzi's key order; read it where the settings are loaded.

## Open questions

None.
