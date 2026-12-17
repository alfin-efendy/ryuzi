---
id: f05-turns-and-streaming/17
type: story
title: "The interactive retry row and the limit labels match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R25, R27]
areas: [turn/retry-row]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: The interactive retry row and the limit labels match their fixtures

## Outcome

While an interactive Turn waits to retry, the spinner row counts down and its label follows the recorded error, the `5-hour limit reached` and `Weekly limit reached` labels with their reset time included. Demo path: run the new terminal tests and see each recorded frame pass.

## Why

Five fixtures are compared by no test, and the first test of R25 fails under load. Spec: f05-turns-and-streaming R25, R27.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/terminal/reset-then-retry-120x40.json` and `tests/fixtures/terminal/rate-limit-429-120x40.json`, when the retries run, then the countdown frames and the label equal the recordings. Verify: a test at the interactive seam compares both fixtures.
- [ ] AC2 Given `tests/fixtures/terminal/retry-after-http-date-529-500-120x40.json` and `tests/fixtures/terminal/x-should-retry-529-and-true-120x40.json`, when the headers change the wait, then the frames equal the recordings. Verify: a test at the interactive seam compares both fixtures.
- [ ] AC3 Given `tests/fixtures/terminal/retry-labels-and-reset-120x40.json`, when a 429 carries the `anthropic-ratelimit-unified-*` headers, then the weekly limit label and its reset time equal the recording. Verify: a test at the interactive seam compares the fixture.
- [ ] AC4 Given a loaded machine, then `a_persistent_401_counts_down_each_wait_and_ends_with_the_invalid_key_row` passes without a timing flake. Verify: the test passes ten runs in a row under the quiet test run rules of `AGENTS.md`.
- [ ] AC5 The ledger rows of R25 and R27 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/retry-row.
Touches shared: none.
Out of scope: the print notice (18) and the retry waits (R22, delivered).

## Hints (may be stale)

The existing tests are in `apps/cli/src/adapters/input/tui/tests.rs` and `apps/cli/tests/terminal_retry.rs`.

## Open questions

None.
