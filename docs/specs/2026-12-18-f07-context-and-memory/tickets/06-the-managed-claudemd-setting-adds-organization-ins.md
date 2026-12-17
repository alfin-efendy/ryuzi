---
id: f07-context-and-memory/06
type: story
title: "The managed claudeMd setting adds organization instructions"
status: ready-for-agent
blocked_by: []
covers: [R9]
areas: [context/managed-instructions]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The managed claudeMd setting adds organization instructions

## Outcome

The `claudeMd` value of the managed settings adds organization-managed instructions to the request, and the same key in any other source is ignored. Demo path: place a managed settings file with `claudeMd` and read the request.

## Why

Nothing records the value, and Ryuzi reads no managed settings file. Spec: f07-context-and-memory R9.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when `claudeMd` is set in the managed settings and in a user settings file, in print mode, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/managed-claude-md-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then the managed text is in the request in the recorded place and the text from the user file is not. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R9 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/managed-instructions.
Touches shared: none.
Out of scope: managed policy, its sources and its trust rules (F09).

## Hints (may be stale)

F09 owns where a managed settings file is read from; read the one key through the loader that F09 gives, and report in the rulings how the file was found.

## Open questions

None.
