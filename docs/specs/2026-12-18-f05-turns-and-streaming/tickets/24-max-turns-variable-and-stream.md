---
id: f05-turns-and-streaming/24
type: story
title: "The max-turns stream and CLAUDE_CODE_MAX_TURNS match the reference"
status: ready-for-agent
blocked_by: []
covers: [R38]
areas: [turn/max-turns]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: The max-turns stream and CLAUDE_CODE_MAX_TURNS match the reference

## Outcome

A print run that reaches the turn limit writes the recorded stream-json, and `CLAUDE_CODE_MAX_TURNS` sets the limit as the reference does. Demo path: run the new tests and see the recorded stream and the variable pass.

## Why

One fixture is compared by no test, and Ryuzi does not read the variable. Spec: f05-turns-and-streaming R38.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/turn-limit-stream.json`, when the limit is reached, then the stream-json records and the exit status equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 The reference's behaviour for `CLAUDE_CODE_MAX_TURNS` set to a value, to zero and to an invalid value, beside and without `--max-turns` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 Given each recorded setting, then the limit that applies, the message and the exit status equal the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 The ledger row of R38 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received.

## Scope

Owns: turn/max-turns.
Touches shared: none.
Out of scope: `--max-budget-usd` (delivered) and the result subtype's shape (f01/R19).

## Hints (may be stale)

The existing tests are the `print_max_turns_*` tests in `apps/cli/tests/print.rs`.

## Open questions

None.
