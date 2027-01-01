---
id: f05-turns-and-streaming/21
type: story
title: "Failed-Turn results and usage results match their fixtures"
status: ready-for-agent
blocked_by: [19]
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

A failed Turn's result names its cause and timing, a prompt refused for want of a credential included, and a Turn's usage adds up every request as the recordings show. Demo path: run the new tests and see each recorded result pass.

## Why

Two fixtures are compared by no test, `retry-result-timing.json` and `print-usage-results.json`. Two more are compared in part: `apps/cli/tests/stream_json.rs::failed_turns_end_with_the_recorded_result_keys` holds the keys and four values of five of the six variants of `failures-json-and-stream-json.json`, and `a_run_without_a_key_answers_with_the_recorded_error_result` holds the refusal for want of a credential. Spec: f05-turns-and-streaming R32, R33.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The resend of a 400 on the main request, which 19 delivers: the two 400 variants of AC1 end in their result only through it.

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the six variants of `tests/fixtures/print/failures-json-and-stream-json.json`, when each runs, then the result's `is_error`, `subtype`, `terminal_reason`, `api_error`, `api_error_status`, `stop_reason`, `num_turns` and `result` equal the recording, and so do the synthetic `assistant` record's `model` (`<synthetic>`), text, `error`, `is_api_error_message`, `api_error_status` and `api_error_type`, the stderr bytes and the exit status. The requests of the two 400 variants belong to 19 and are not compared here. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given the six variants of `tests/fixtures/print/retry-result-timing.json`, when each runs, then the result's `duration_api_ms` is above 0 and `time_to_request_ms` is present after a retry that recovered, and after the final failure with `x-should-retry: false` `duration_api_ms` is 0 and `time_to_request_ms` is absent, in json and in stream-json, with the recorded `result`, `terminal_reason`, `api_error_status`, stderr bytes and exit status (0, 0 and 1 for control, recovered and failed). The recorded durations are single observations and are not compared as numbers. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/print/no-key-json-and-stream-json.json` and exactly one Provider without access that lists the Model (the case the recording measured), when `-p` runs without a credential in json and in stream-json, then stdout holds the recorded one object, or the three records, with `is_error` true, `subtype` `success`, `terminal_reason` `api_error`, `api_error` `no_credential`, `api_error_status` null and the 33-character `result` `Not logged in · Please run /login`, stderr is empty and the exit status is 1. When several Providers without access list the Model, the refusal stays on stderr with the wording of ADR 0036, and the exit status is 1. Verify: a test at the executable seam compares the fixture for the first case, and a second test pins the second.
- [ ] AC4 Given the 22 variants of `tests/fixtures/print/print-usage-results.json` and the two json variants of AC1 that cut every attempt, when each runs, then `usage` equals the recording (the reply's usage object as sent, a follow-up's two requests added, `input_tokens` 132 and `output_tokens` 11 after the 11 cut attempts), and the token counts, cache writes by duration and `webSearchRequests` of `modelUsage` equal the recording, with `outputTokens` 22 for the cut attempts. The values that ADR 0020 sets differ from the recording on purpose: `total_cost_usd` and `costUSD` are 0, `contextWindow` and `maxOutputTokens` are 0 when no Provider listing gives them, `provider` is the Provider's id in Ryuzi's registry and `costBasis` is `unknown`. Verify: a test at the executable seam compares the fixtures and asserts those five values.
- [ ] AC5 The ledger rows of R32 and R33 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The recordings' placeholders (`{ms}`, `{uuidN}`, `{isoTime}`, `{mockPort}`) match by kind. Where a recorded argv has no `--model` (the failures and usage fixtures), the test adds `--model claude-opus-5-5`, the Model the mock targets, because print mode has no default Model (ADR 0020). The comparator's variables in the recordings that Ryuzi names differently (`CLAUDE_CONFIG_DIR`, `CLAUDE_CODE_DISABLE_CLAUDE_MDS`) are set under their Ryuzi names (ADR 0004, ADR 0026). The existing tests guard the behaviour already delivered and are not edited.

## Edge cases to pin

- A failure text that names the Provider's base-URL variable keeps `ANTHROPIC_BASE_URL`, which ADR 0004 leaves unchanged.

## Scope

Owns: turn/result-fields.
Touches shared: the result writer (F01 owns its shape; this ticket changes the values only).
Out of scope: the shape of the result record (f01/R19, f01/R21), the cost and limit values ADR 0020 replaces, and the comparison of the same fixtures' record shapes by f01-cli-and-print/08.

## Hints (may be stale)

The existing tests are in `apps/cli/tests/stream_json.rs` and `apps/cli/tests/print.rs`. The refusal for want of a credential for text output is in `apps/cli/src/adapters/input/print.rs` (`refused`) and `apps/cli/src/adapters/input/selection.rs`.

## Open questions

None.
