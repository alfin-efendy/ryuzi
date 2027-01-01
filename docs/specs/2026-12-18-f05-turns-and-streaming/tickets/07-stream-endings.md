---
id: f05-turns-and-streaming/07
type: story
title: "Stream endings around message_delta match their fixtures"
status: ready-for-agent
blocked_by: [02]
covers: [R9]
areas: [turn/stream-endings]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: Stream endings around message_delta match their fixtures

## Outcome

A stream that ends around `message_delta`, or is cut after a block has stopped, ends the Turn as every recorded ending shows, in print and interactively, except where the reference re-sends a request after response content has streamed and ADR 0009 leaves that out. Demo path: run the new tests of the four fixtures and see each ending pass.

## Why

Four fixtures are compared by no test. Spec: f05-turns-and-streaming R9.

R9 asks for the continuation by a new streaming request after a cut at `content_block_stop`. That request carries the partial reply and a reminder, so it is new content and no re-send of the cut request. ADR 0009 (amended 2027-01-01) says so and keeps its rule for every identical re-send after content has streamed.

## Interfaces

Consumes (exists at this ticket's base):
- The test that compares `tests/fixtures/terminal/interactive-stream-endings-120x40.json` (from 02)
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/stream-endings-around-message-delta.json`, when each of its 20 variants runs (ten endings, each in text and in stream-json), then stdout, the requests sent and the exit status equal the recording. The endings are: `orderly-end-after-message-delta`, `fin-after-message-delta` and `rst-after-message-delta` (every block closed) complete the reply with one request; `block-open-at-message-delta-orderly` drops the open block and sends the no-content follow-up of ADR 0039 as a second streaming request; `content-block-after-message-delta` still reads the block, and only the last block's text is the result; `null-stop-reason` is accepted; `orderly-end-after-content-block-stop`, `fin-after-content-block-stop` and `rst-after-content-block-stop` send a continuation request 13 to 30 ms later, with the partial assistant message and a user message of `<system-reminder>`, the continuation reminder and `</system-reminder>` carrying `cache_control` `ephemeral`, and stream-json writes the reminder's text as a `user` record with `isSynthetic` true, `num_turns` is 2, text mode prints only the continuation, the exit status is 0 and stderr is empty. The continuation reminder is compared in two parts, by ADR 0025: word for word up to `Your response above was cut off mid-stream.`, and the rest by the facts it carries (resume directly from where the reply stops, no apology, no recap, and answer the request from the start if none of it survived). `block-open-at-message-delta-rst` is a reset with a block still open after `message_delta`: the reference re-sends the same request without streaming, which ADR 0009 leaves out, so Ryuzi sends one request and ends the Turn once with the failure that the `nonstreaming-disable` variant of `tests/fixtures/print/nonstreaming-switch.json` records for the same cut (`API Error: Connection to the API was lost (StreamTruncated).`, exit status 1). Verify: a test at the executable seam compares the fixture in the fields it records, leaving out the system prompt and the tool descriptions, which are Ryuzi's own wording (ADR 0025).
- [ ] AC2 Given `tests/fixtures/print/continuation-cut-twice.json`, when the stream is cut twice at `content_block_stop`, then the continuing streaming requests and the output equal the recording: `num_turns` 3, `result` `CONTINUE_LAST`, request 3 retains `CONTINUE_FIRST` and `CONTINUE_SECOND` and carries the earlier reminder as a plain string at `messages[3]`, only the newest continuation block has `cache_control` `ephemeral`, the exit status is 0 and stderr is empty. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/print/cut-thinking-or-tool.json`, when each of its four variants runs, then stdout, the requests and the exit status equal the recording for `cut-thinking-stop` (the `thinking` block `CUT_THOUGHT` with an empty `signature`, no retry record, and no thinking block carried into the second request) and for `cut-tool-stop` (the `Read` of `probe.txt` runs and request 2 carries it with its `tool_result`, after `API Error: Connection lost mid-response. The response above may be incomplete.`, `num_turns` 2). For `cut-thinking-delta` and `cut-tool-delta` the reference records `system/api_retry` and re-sends identical bytes after content has streamed, which ADR 0009 leaves out, so Ryuzi sends one request and ends the Turn once as `apps/cli/tests/stream_json.rs::a_stream_cut_after_its_response_started_ends_the_turn_once` ends it. Verify: a test at the executable seam compares the fixture in the fields it records.
- [ ] AC4 Given `tests/fixtures/terminal/interactive-stream-endings-120x40.json`, when the `ending-eof` and `ending-rst-closed` variants run, then `❯ ENDING_INPUT`, `● ENDING_PART` and the row `∷ API Error: Connection lost mid-response. The response above may be incomplete.` appear in rows 6, 8 and 10, one request is sent and no completion row is drawn. When the `ending-rst-open` variant runs, where the reference re-sends without streaming and ADR 0009 leaves that out, then `● ENDING_PART` stays in its row, one request is sent, and the row `∷ API Error: Connection to the API was lost (StreamTruncated).` follows, the text that AC1 takes for the same cut in print. Verify: the test of 02 is extended for these three variants and their error rows, and compares the fixture with that one difference.
- [ ] AC5 Given a reply whose first text block is complete and on the screen, when the connection drops inside the second block, then the first block stays on the screen with the error row under it, stands in the Session record, and goes with the next request (the reference lost a shown part until 2.1.339, changelog 2.1.339). Verify: a test at the interactive seam drops the connection, compares the rows before and after, and reads the next request.
- [ ] AC6 The ledger row of R9 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/stream-endings.
Touches shared: the test of 02 that compares the interactive endings fixture.
Out of scope: the completion row (02), a cut after the response started (R10, delivered), and the request without streaming after cuts before any content (08).

## Hints (may be stale)

The existing test is `apps/cli/tests/stream_json.rs::a_stream_that_ends_after_its_stop_reason_completes_the_turn`.

## Open questions

None.
