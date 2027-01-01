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

`tests/fixtures/print/non-opus-overload.json` is compared by no test. It records four 529s retried on a Model the rule does not cover. The fixtures of AC1 and AC2 run in `apps/cli/tests/stream_json.rs::a_retried_error_status_writes_an_api_error_row_into_the_session_journal`, which compares the number of requests, stderr and the exit status. The range of the wait, the identical bytes and the `system/api_retry` record are still open. Today Ryuzi ends the Turn at the third 529 on every Model. Spec: f05-turns-and-streaming R23, R24.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 20, 23 and 31 build on it):
- `the consecutive-overload rule`: with no fallback Model named, the third consecutive 529 on the main request ends the Turn with `API Error: Repeated 529 Overloaded errors. …` when the Model's id names the opus, fable or mythos family (`claude-opus-…`, `claude-fable-…`, `claude-mythos-…`). With a fallback Model named, the same count starts the switch to it instead (31). On any other Model with no fallback Model named, a 529 is retried like any other retried failure, up to 10 retries. Sources: chunk-apeq4vjx.js (`dEe=3` and the test `I8e(ju)||g5t(ju)||JEo(ju)`), and `tests/fixtures/print/non-opus-overload.json` for `claude-sonnet-4-6`.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/x-should-retry-true-529.json`, when a 529 carries `x-should-retry: true`, then the 529 is retried once after the first backoff wait (500 to 625 ms), the second request is byte-identical to the first, stream-json writes one `system/api_retry` record (`attempt` 1, `error_status` 529, `error` `overloaded`), stderr is empty and the exit status is 0. Verify: a test at the executable seam compares the text and stream-json variants.
- [ ] AC2 Given `tests/fixtures/print/retry-after-http-date-529-500.json`, when a 529 or a 500 carries a `retry-after` that is an HTTP-date an hour ahead, then the date neither lengthens the wait nor ends the Turn: the failure is retried once after the first backoff wait (500 to 625 ms), byte-identical, and the Turn succeeds with one `system/api_retry` record (`overloaded` for the 529, `server_error` for the 500). Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/print/non-opus-overload.json`, when four 529s answer on `claude-sonnet-4-6` with no fallback Model, then four `system/api_retry` records follow (`attempt` 1 to 4, `max_retries` 10, waits within the backoff ranges 500 to 625, 1000 to 1250, 2000 to 2500 and 4000 to 5000 ms), the fifth request is byte-identical to the first four and gets the reply `OVERLOAD_RECOVERED`, stderr is empty and the exit status is 0. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 Given three consecutive 529s on a Model whose id names the opus family, and given the same on a Model id that names none of the three families, then the first ends the Turn at the third 529 and the second retries a fourth time. Verify: a unit test of `crates/ryuzi-engine/src/domain/retry.rs`.
- [ ] AC5 The ledger rows of R23 and R24 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. Waits are compared by the backoff rule's ranges.

Requests are compared by model, stream flag and functional text. The system prompt and the tool descriptions are Ryuzi's own wording (ADR 0025) and are not compared by characters. Retried requests are compared with the first request of the same Turn, byte for byte.

## Edge cases to pin

- The existing three-529 tests run on a Model whose id names the opus family, so that they still apply the rule.

## Scope

Owns: turn/retry-headers.
Touches shared: `crates/ryuzi-engine/src/domain/retry.rs` (the wait and the overload count).
Out of scope: the fallback Model after the third overload (31), the variable that applies the rule to every Model (23), the retry variables (20), and whether the rule is skipped on a claude.ai subscription sign-in, as the reference's condition `!Ot()` skips it (not recorded: the harness uses no sign-in).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/stream_json.rs` and `crates/ryuzi-engine/src/domain/retry.rs`.

## Open questions

None.
