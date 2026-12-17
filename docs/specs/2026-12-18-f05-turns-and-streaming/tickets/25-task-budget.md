---
id: f05-turns-and-streaming/25
type: story
title: "--task-budget sends the API-side task budget"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [turn/task-budget]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: --task-budget sends the API-side task budget

## Outcome

`--task-budget <tokens>` sends the API-side task budget with each request and refuses a value that is not a positive integer, as the reference does. Demo path: run `ryuzi -p --task-budget 20000` against the mock Provider and read the request's budget.

## Why

Nothing records the option, and Ryuzi lists it as hidden only. Spec: f05-turns-and-streaming R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `--task-budget` with a valid value, zero, a negative value and a non-number, with the request that carries the budget and the refusal message is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a valid value, then each request carries the recorded budget field. Verify: a test at the executable seam compares the fixture against the requests the mock Provider received.
- [ ] AC3 Given an invalid value, then stderr and the exit status equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger row of R40 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received.

## Scope

Owns: turn/task-budget.
Touches shared: the root parser (one hidden option becomes real) and the request builder (one field).
Out of scope: `--max-budget-usd` (delivered).

## Hints (may be stale)

The reference declares the option in chunk-ht86dyvc.js and builds `task_budget` in chunk-apeq4vjx.js.

## Open questions

None.
