---
id: f05-turns-and-streaming/21
type: story
title: "Failed-Turn results and usage results match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R32, R33]
areas: [turn/result-fields]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: Failed-Turn results and usage results match their fixtures

## Outcome

A failed Turn's result names its cause and timing, a prompt refused for want of a credential included, and a Turn's usage and cost add up every request as the recordings show. Demo path: run the new tests and see each recorded result pass.

## Why

Three fixtures are compared by no test, and a prompt refused for want of a credential writes no result. Spec: f05-turns-and-streaming R32, R33.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/failures-json-and-stream-json.json` and `tests/fixtures/print/retry-result-timing.json`, when each recorded failure runs, then the result's `is_error`, `terminal_reason`, `api_error`, `api_error_status`, the synthetic `assistant` message and the timing keys equal the recordings. Verify: a test at the executable seam compares both fixtures.
- [ ] AC2 Given a prompt refused for want of a credential, in json and in stream-json, then the output and the exit status equal the recording. Verify: a test at the executable seam compares the fixture of AC1, or a new fixture recorded by the measuring rules of `AGENTS.md`.
- [ ] AC3 Given `tests/fixtures/print/print-usage-results.json`, when each recorded Turn runs, then `usage`, `modelUsage` and the cost equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger rows of R32 and R33 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received.

## Scope

Owns: turn/result-fields.
Touches shared: the result writer (F01 owns its shape; this ticket changes the values only).
Out of scope: the shape of the result record (f01/R19, f01/R21).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/stream_json.rs` and `apps/cli/tests/print.rs`.

## Open questions

None.
