---
id: f07-context-and-memory/20
type: story
title: "The prompt cache lifetime follows its settings, variables and account"
status: ready-for-agent
blocked_by: [19]
covers: [R30]
areas: [context/cache-markers]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: The prompt cache lifetime follows its settings, variables and account

## Outcome

The prompt cache lifetime of the main conversation and of sub-agents is 5 minutes or 1 hour, chosen as the reference chooses. Demo path: set the lifetime variable and read the marker's `ttl`.

## Why

Nothing records the lifetime choice, and Ryuzi reads none of its settings or variables. Spec: f07-context-and-memory R30.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The marker placement and its switches (from 18, 19)
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when each lifetime setting and variable is set in turn, for the main conversation and for a sub-agent, in print mode, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/cache-lifetime-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then the lifetime of each marker equals the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R30 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/cache-markers.
Touches shared: none.
Out of scope: a Provider's own cache limits (F04).

## Hints (may be stale)

The account part of the reference rule is applied to a Provider-agnostic account as the recording shows; report it as a ruling.

## Open questions

None.
