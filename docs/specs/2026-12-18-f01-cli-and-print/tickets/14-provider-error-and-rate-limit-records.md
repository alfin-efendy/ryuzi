---
id: f01-cli-and-print/14
type: story
title: "Print writes api_error and rate_limit_event records"
status: ready-for-agent
blocked_by: []
covers: [R29, R41]
areas: [stream/provider-records]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: Print writes api_error and rate_limit_event records

## Outcome

A Provider error writes a `system/api_error` record, and a rate limit writes a `rate_limit_event` record, with the reference's keys. Demo path: run a Turn against a mock Provider that fails and one that reports a rate limit, and read the records.

## Why

Ryuzi writes `api_retry` but no `api_error`, and no record for a rate limit. Spec: f01-cli-and-print R29, R41.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a Provider error and a rate limit, in stream-json is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording of a Provider error, when the same failure runs in Ryuzi, then a `system/api_error` record equal to the recorded one in keys and order is written. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given the recording of a rate limit, when the same report arrives in Ryuzi, then a `rate_limit_event` record with its rate limit information equal to the recorded one is written. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger rows of R29 and R41 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`. The existing retry record test is a guard.

## Scope

Owns: stream/provider-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: how Ryuzi retries or limits requests, which belongs to F05.

## Hints (may be stale)

The existing retry test is in `apps/cli/tests/stream_json.rs`.

## Open questions

None.
