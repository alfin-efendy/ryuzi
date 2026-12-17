---
id: f07-context-and-memory/17
type: story
title: "The token usage switch adds a token usage attachment"
status: ready-for-agent
blocked_by: []
covers: [R27]
areas: [context/token-usage]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: The token usage switch adds a token usage attachment

## Outcome

The token usage switch adds a token usage attachment to the context, as the reference does. Demo path: set the switch and read the request after the first Turn.

## Why

Nothing records the attachment, and Ryuzi sends none. Spec: f07-context-and-memory R27.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when the token usage switch is set, over two Turns, in print mode, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/token-usage-attachment-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same Turns, then the attachment is in the recorded place with the recorded keys. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R27 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/token-usage.
Touches shared: none.
Out of scope: the task budget reminder (F05).

## Open questions

None.
