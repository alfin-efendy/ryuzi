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

`--task-budget <tokens>` sends the API-side task budget with each request of a Turn on the Anthropic Provider and refuses a value that is not a positive integer, as the reference does. Demo path: run `ryuzi -p --task-budget 20000` against the mock Provider and read the request's budget.

## Why

Nothing records the option, and Ryuzi lists it as hidden only. Spec: f05-turns-and-streaming R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `--task-budget` with a valid value, with zero, with a negative value, with a decimal and with a non-number is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The fixture records, for a valid value, the budget member of each request of a Turn that uses a tool (the request body and the `anthropic-beta` header), and for an invalid value the stderr bytes, the exit status and that no request is sent. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a valid value, when a print Turn that uses one tool sends its two requests, then each request carries the recorded budget member (the reference builds it as `output_config.task_budget` with `type` `tokens` and `total` the value) and the recorded `anthropic-beta` value that goes with it. Verify: a test at the executable seam compares the fixture against the requests the mock Provider received.
- [ ] AC3 Given an invalid value, then stderr and the exit status equal the recording, and the refusal is raised before any request. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 Given a Turn whose Provider is not Anthropic, or a Combo that holds one, then the option is refused before any request with one stderr line that names the option and the Provider, and the exit status is 1, because that API has no such member and an option is never reported as applied when it is not. Verify: a test at the executable seam with a mock OpenAI Provider and one with a Combo.
- [ ] AC5 The ledger row of R40 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. A run that the recording gives no `--model` gets `--model claude-opus-5-5` (ADR 0020). The request's `anthropic-beta` header carries only the values Ryuzi uses (ADR 0037). Guard that already holds: root help does not list `--task-budget`, as in the reference, where the option is hidden.

## Scope

Owns: turn/task-budget.
Touches shared: the root parser (one hidden option becomes real) and the request builder (one field).
Out of scope: `--max-budget-usd` (delivered).

## Hints (may be stale)

The reference declares the option in chunk-ht86dyvc.js with the refusal text `--task-budget must be a positive integer`, and builds `task_budget` in chunk-apeq4vjx.js. The recording harness has no system ripgrep, so a new recording uses `Read` calls, not `Glob`.

## Open questions

None.
