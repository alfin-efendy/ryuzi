---
id: f01-cli-and-print/08
type: story
title: "Result and stream-json input records match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R21, R23]
areas: [print/result-records]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: Result and stream-json input records match their fixtures

## Outcome

The failure results of json and stream-json, a run without a key, and the batching of stream-json input records are compared with their recordings, and Ryuzi matches them. Demo path: run the new tests and see each fixture pass.

## Why

Three fixtures are compared by no test. Spec: f01-cli-and-print R21, R23.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/failures-json-and-stream-json.json`, when each recorded failure runs in json and in stream-json, then the result record has the recorded subtype and keys in the recorded order. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/print/no-key-json-and-stream-json.json`, when a run without a key ends in json and in stream-json, then stdout, stderr and the exit status equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/print/stream-json-input-batching.json`, when two user records are sent and the second arrives while the first Turn runs, then the second is joined into the Turn after the first, as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger rows of R21 and R23 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: print/result-records.
Touches shared: none.
Out of scope: `error_max_structured_output_retries` (09).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/print.rs` and `apps/cli/tests/stream_json.rs`.

## Open questions

None.
