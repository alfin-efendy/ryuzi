---
id: f05-turns-and-streaming/09
type: story
title: "A damaged stream fails the request and API_TIMEOUT_MS sets the request timeout"
status: ready-for-agent
blocked_by: []
covers: [R12, R14]
areas: [turn/stream-damage-and-timeout]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: A damaged stream fails the request and API_TIMEOUT_MS sets the request timeout

## Outcome

A stream with a damaged frame inside an open content block fails the request instead of running a tool on incomplete input, unless `RYUZI_DISABLE_STREAM_DAMAGE_CHECK` (the reference's `CLAUDE_CODE_DISABLE_STREAM_DAMAGE_CHECK`, renamed by ADR 0004) turns the check off. `API_TIMEOUT_MS`, which keeps its name because it has no product prefix (ADR 0004), sets the request timeout, and a request that times out fails with `Request timed out`. Demo path: run a print Turn against a mock reply with a damaged frame and see that no tool ran.

## Why

Ryuzi reads neither variable. Spec: f05-turns-and-streaming R12, R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 08 builds on it):
- `API_TIMEOUT_MS` sets the request timeout, and a request that times out fails with `Request timed out` (R14)

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/print/stream-damage-print.json` and `tests/fixtures/terminal/stream-damage-120x40.json` hold one damaged frame of each of the four reasons, before and after the first `content_block_start`, with the variable unset, `1` and `0`, from 2.1.358. Verify: the fixtures exist and name the build, and `make docs-check` accepts them.
- [ ] AC2 Given each recorded damaged stream, then the output, the requests sent, whether a tool ran and the exit status equal the recording. Where the recording shows a request sent after response content had streamed, Ryuzi sends none (ADR 0009) and ends the Turn once as `apps/cli/tests/stream_json.rs::a_stream_cut_after_its_response_started_ends_the_turn_once` ends it. The test sets the variable as `RYUZI_DISABLE_STREAM_DAMAGE_CHECK`, and Ryuzi never reads `CLAUDE_CODE_DISABLE_STREAM_DAMAGE_CHECK`. Verify: a test at the executable seam compares the fixtures.
- [x] AC3 The behaviour of the reference is recorded: `tests/fixtures/print/api-timeout-print.json` and `tests/fixtures/terminal/api-timeout-120x40.json` hold `API_TIMEOUT_MS` short, `0`, invalid and unset against late replies, with the message and the requests, from 2.1.358. Verify: the fixtures exist and name the build, and `make docs-check` accepts them.
- [ ] AC4 Given each recorded value of `API_TIMEOUT_MS`, then the failure message that opens with `Request timed out`, the retries and the exit status equal the recording. The recorded message names `API_TIMEOUT_MS` and no other variable. Verify: a test at the executable seam compares the fixtures.
- [ ] AC5 The ledger rows of R12 and R14 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Edge cases to pin

- The user reads `API Error: Stream event unreadable`. The text `Stream failed as damaged (<reason>)` goes only to the debug log (`debugLogWarnings` of the print fixture).
- The check does not see a damaged frame before the first `content_block_start` or between two blocks. The tool then runs on the whole input (the `-before-` cases and `between-blocks`).
- `ON` turns the check off as `on` does. `false` leaves it on (`after-on`, `after-false`).
- With no whole block streamed, the reference sends the same messages once more without streaming (R11, ticket 08), also after a delta of the open block. The `-nofallback` cases show the end of the Turn without that request.
- After a whole block, print goes on from it, at most three more times, and then fails with `API Error: The response stream was malformed. The response above may be incomplete.` (`second-block`, `every-second-block`). The shell sends no further request (`shell-second-block`).
- A timed out request is retried with the usual count and waits, and no request without streaming follows (`timeout-2000`, `timeout-2000-nofallback`). The message ends `set API_TIMEOUT_MS above <value>.`.
- `0` and a negative number are no timeout. An empty or invalid value is 600 s. `2000ms` and `2e3` are 2 s.
- The timeout ends a wait for the response only. It does not end a stream that has begun (`slow-before-first-event`, `slow-between-deltas`).
- The request without streaming has the same timeout and message (`timeout-2000-on-fallback`).

## Scope

Owns: turn/stream-damage-and-timeout.
Touches shared: the stream reader and the request sender (one timeout).
Out of scope: the idle limit and the stall row (10).

## Hints (may be stale)

The reference's frame check is `Pm` in `chunk-vxc4zt44.js` of 2.1.337. The message for the user is not the text of the debug log.

## Open questions

None.
