---
id: f05-turns-and-streaming/16
type: story
title: "retry-after, x-should-retry and the overload rule match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R23, R24]
areas: [turn/retry-headers]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: retry-after, x-should-retry and the overload rule match their fixtures

## Outcome

The `retry-after` and `x-should-retry` headers change the wait or end the Turn as the recordings show, and the third consecutive 529 ends the Turn only on the Models the reference applies the rule to. Demo path: run the new tests and see each recorded request sequence pass.

## Why

Three fixtures are compared by no test, and one records four 529s retried on a Model the rule does not cover. Spec: f05-turns-and-streaming R23, R24.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 20 and 23 builds on it):
- `the consecutive-overload rule`: the Models it covers, as `tests/fixtures/print/non-opus-overload.json` records

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/x-should-retry-true-529.json`, when a 529 carries `x-should-retry: true`, then the waits and the number of requests equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/print/retry-after-http-date-529-500.json`, when a 529 or a 500 carries an HTTP-date `retry-after`, then the waits equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/print/non-opus-overload.json`, when four 529s answer on a Model the rule does not cover, then four retries follow and the output and exit status equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger rows of R23 and R24 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. Waits are compared by the backoff rule's ranges.

## Scope

Owns: turn/retry-headers.
Touches shared: `crates/ryuzi-engine/src/domain/retry.rs` (the wait and the overload count).
Out of scope: the fallback Model after the third overload (23).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/stream_json.rs` and `crates/ryuzi-engine/src/domain/retry.rs`.

## Open questions

None.
