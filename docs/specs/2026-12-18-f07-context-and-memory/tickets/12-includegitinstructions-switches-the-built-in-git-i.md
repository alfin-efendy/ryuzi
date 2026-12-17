---
id: f07-context-and-memory/12
type: story
title: "includeGitInstructions switches the built-in git instructions"
status: ready-for-agent
blocked_by: [11]
covers: [R19, R49]
areas: [context/git-instructions]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: includeGitInstructions switches the built-in git instructions

## Outcome

The `includeGitInstructions` setting and its environment switch include or leave out the built-in commit and pull request instructions of the system prompt. Demo path: set the key to `false` and read the system field.

## Why

Nothing records the key or its switch, and Ryuzi reads neither. Spec: f07-context-and-memory R19, R49.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when `includeGitInstructions` is true and false, and its environment switch is set to each value, in print mode, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/git-instructions-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then the system field holds or lacks the instructions as recorded, and the switch wins over the key as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R19 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC4 R49: The `attribution` setting (and the deprecated `includeCoAuthoredBy`) sets the attribution text the Model adds to git commits and pull requests, and `CLAUDE_CODE_SUPPRESS_SESSION_ATTRIBUTION` leaves out the Session link. Verify: a test at the family's acceptance seam compares a new recording of the reference, and the ledger row of R49 names that test as its proof.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/git-instructions.
Touches shared: none.
Out of scope: the commit and pull request attribution (F08).

## Hints (may be stale)

The environment switch is named under the namespace rule of ADR 0004.

## Open questions

None.
