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
- The mock Provider with scripted replies, error statuses and held streams (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/failures-json-and-stream-json.json`, when each of its variants runs (json with every streaming attempt reset or dropped; stream-json with a 401 on every attempt, with a 400 on every attempt, with a 401 then a success and with a 400 then a success), then the result record has the recorded `subtype` and the recorded keys in the recorded order. A failed run keeps `subtype` `success` with `is_error` true and the recorded `terminal_reason` (`api_error`), as the recording has it; stderr is empty and the exit status is the recorded one (1 for a failed run, 0 after a success). Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/print/no-key-json-and-stream-json.json`, when a run without a key ends in json and in stream-json, then stdout, stderr and the exit status equal the recording after its normalizations. The result has `is_error` true, `subtype` `success`, `terminal_reason` `api_error`, `api_error_status` null and `api_error` `no_credential`, and its `result` is the line that text mode writes on stdout for the same run (`Not logged in · Please run /login` for one Provider, ADR 0036). Stderr is empty, the exit status is 1 and no request is sent. The runs with a key complete as the fixture's controls say. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given the variants `three-records-at-once`, `five-records-at-once`, `five-records-with-blank-lines`, `crlf-and-whitespace-line`, `one-record-per-result`, `records-written-while-the-first-streams`, `malformed-line-while-the-first-streams` and `malformed-line-after-the-first-result` of `tests/fixtures/print/stream-json-input-batching.json`, when the user records are sent as each variant writes them, then the records already waiting when a Turn ends are joined by LF into one user message and run as the next Turn, as recorded (three or five records at once give two Turns and two requests; a host that waits for each result gets one Turn per record; blank lines, CRLF and a whitespace-only line are skipped). A line that is not JSON ends the process at once with exit 1 and the stderr line the fixture gives (`Error parsing streaming input line (type=unknown, 16 chars): SyntaxError` for its 16-character line), with no assistant record and no result for a Turn that is still streaming, and after a finished Turn's records otherwise. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger rows of R21 and R23 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`. A comparison that passes on its first run is kept as proof, and the pull request says so.

## Scope

Owns: print/result-records.
Touches shared: none.
Out of scope: `error_max_structured_output_retries` (09).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/print.rs` and `apps/cli/tests/stream_json.rs`. The retries of the failure variants follow ADR 0040. The reference's rule for joining is in chunk-f1f52pf1.js (`OC` joins the texts with LF).

## Open questions

None.
