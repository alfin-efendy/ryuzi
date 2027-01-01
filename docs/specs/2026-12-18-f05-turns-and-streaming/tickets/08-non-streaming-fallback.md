---
id: f05-turns-and-streaming/08
type: story
title: "The non-streaming request after stream cuts matches its fixtures"
status: ready-for-agent
blocked_by: [09]
covers: [R11]
areas: [turn/non-streaming-fallback]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: The non-streaming request after stream cuts matches its fixtures

## Outcome

After repeated stream cuts before any response content, the request is sent once more without streaming to the same destination. `RYUZI_DISABLE_NONSTREAMING_FALLBACK` and `RYUZI_NONSTREAMING_TIMEOUT_RETRIES` (the reference's `CLAUDE_CODE_DISABLE_NONSTREAMING_FALLBACK` and `CLAUDE_CODE_NONSTREAMING_TIMEOUT_RETRIES`, renamed by ADR 0004) change it as the reference does. After a cut with response content already streamed, no request is sent again (ADR 0009). Demo path: run the new tests and see each recorded request sequence pass.

## Why

Two fixtures are compared by no test, and Ryuzi reads neither variable. In the shell the reference also tells of the change with a row that starts `Streaming response ended before any complete data was received. Retrying without streaming.`, once in a Session (`chunk-7pst6nva.js`), and no criterion held it. Spec: f05-turns-and-streaming R11.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- `API_TIMEOUT_MS` sets the request timeout (from 09)
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/connection-reset-non-streaming-fallback.json`, when each of its four variants runs (eleven resets after `message_start` or after a text delta, then a reply), then Ryuzi sends one request and ends the Turn once as `apps/cli/tests/stream_json.rs::a_stream_cut_after_its_response_started_ends_the_turn_once` ends it, and sends no request without streaming. The reference's 12 requests and its printed `Hello world.` are the re-sends that ADR 0009 leaves out (`expected.adr0009` of the fixture). Given both variants of `tests/fixtures/print/nonstreaming-switch.json` (`nonstreaming-unset` and `nonstreaming-disable`), when the stream is reset after a text delta and `message_delta` with a block still open, then Ryuzi sends one request, writes the synthetic `assistant` record and the `result` of the `nonstreaming-disable` variant (`is_error` true, `terminal_reason` `api_error`, `api_error` `connection_failed`, a result that starts `API Error: Connection to the API was lost (StreamTruncated).`), writes no `api_retry` record, prints neither `FALLBACK_PART` nor `FALLBACK_REPLY`, and exits 1. Stderr is not compared, because it holds the reference's warning about the unknown Model, which F04 owns. Verify: a test at the executable seam compares both fixtures.
- [ ] AC2 The reference's behaviour for `CLAUDE_CODE_DISABLE_NONSTREAMING_FALLBACK` set to `1` and unset, and for `CLAUDE_CODE_NONSTREAMING_TIMEOUT_RETRIES` set to `0`, to a positive value and to an invalid value, is recorded as a fixture beside the existing ones. Each case runs eleven resets before `message_start` (the shape of `tests/fixtures/print/connection-reset-after-response-start.json`) and then a request without streaming that the mock Provider answers late, with `API_TIMEOUT_MS` set short, and records the requests that follow. One more case runs the eleven resets in the shell at 120x40 in two Turns of one Session, and records the rows. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used. The recording is made only through the harness whose rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` (print mode or a terminal, on loopback, no sign-in, nothing read from the user's home).
- [ ] AC3 Given each recorded case, then the requests sent and the result equal the recording. The test sets the variables as `RYUZI_DISABLE_NONSTREAMING_FALLBACK` and `RYUZI_NONSTREAMING_TIMEOUT_RETRIES`, and Ryuzi never reads the `CLAUDE_CODE_` names (ADR 0004). Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 Given the request without streaming, then no request goes to another Provider or destination. Verify: the same tests assert the destination of every request the mock Provider received.
- [ ] AC5 Given the shell, when a Turn goes on without streaming for the first time in the Session, then the recorded row is drawn, with Ryuzi's name where it names the reference's (ADR 0003), and the second time it is drawn or left out as recorded. Verify: a test at the interactive seam compares the fixture.
- [ ] AC6 The ledger row of R11 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The row of AC5 is observed at AS2, 120x40. A request is compared in the fields the fixture records. The system prompt and the tool descriptions are Ryuzi's own wording (ADR 0025) and are left out.

## Scope

Owns: turn/non-streaming-fallback.
Touches shared: the request sender (the streaming flag), and the ending of a stream reset with a block still open after `message_delta`, which AC1 here and AC1 of 07 (the `block-open-at-message-delta-rst` variant) both assert; the ticket that lands second reuses the first one's code and does not build it again.
Out of scope: a cut after the response started (R10, delivered; ADR 0009), the continuation after a cut at `content_block_stop` (07), and the request timeout itself (09).

## Hints (may be stale)

The existing test is `apps/cli/tests/stream_json.rs::a_cut_after_the_status_line_is_retried_and_then_sent_once_without_streaming`.

## Open questions

None.
