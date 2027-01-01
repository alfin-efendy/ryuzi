---
id: f05-turns-and-streaming/10
type: story
title: "A stalled stream shows the stall row and the idle limits are read"
status: ready-for-agent
blocked_by: []
covers: [R13]
areas: [turn/stall-row]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: A stalled stream shows the stall row and the idle limits are read

## Outcome

A main request whose stream writes no event for 45 s shows `Waiting for API response · will retry in …`, and after the idle limit the client closes the stream and, before any response content, sends the same request again. The idle, first-byte and watchdog variables set the limits as the reference does, under Ryuzi's names (`CLAUDE_<X>` becomes `RYUZI_<X>`, ADR 0004). Demo path: run the new terminal tests and see the two recorded stall fixtures pass.

## Why

Two fixtures record the stall row, and Ryuzi draws no row and keeps its own fixed idle limit. Two limits changed or are not pinned:

- On a base URL of the user's own the reference waits for the first response for 5 minutes, where it was 5 to 6 before, and `CLAUDE_STREAM_IDLE_TIMEOUT_MS` raises that (changelog 2.1.347). Ryuzi waits 600 s there (`REQUEST_TIMEOUT` in `crates/ryuzi-engine/src/adapters/output/anthropic/client.rs`).
- 2.1.337 closes a stream that sends only pings at the idle limit, after its thirtieth ping, and Ryuzi keeps waiting. 2.1.354 stopped cutting long replies that still send pings on two cloud platforms (changelog 2.1.354), so the rule is measured again.

Spec: f05-turns-and-streaming R13.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/terminal/stall-row-120x40.json`, when a stream is held before `message_start`, then the spinner row becomes `✻ Waiting for API response · will retry in 4m 15s · check your network` 45 s after the request or after the last event, counts down once a second to `1s`, and the title and the footer keep their running state; at 300 s with no event the client closes the stream and sends the same streaming request again, identical in body and headers, and the spinner returns with no retry row, attempt count or error, one row higher than the stall row stood and with the tip row under it, as the fixture has them. Given `tests/fixtures/terminal/stall-after-block-120x40.json`, when a stream is held after the text block `STALL_FIRST`, then `● STALL_FIRST` stays drawn while the spinner counts the elapsed time and tokens; in the default run the stall row shows `4m 7s`, Esc shows the interruption marker, and the next prompt sends a second request that retains `STALL_FIRST` and gets its reply, with no automatic retry; in the watchdog run (`RYUZI_ENABLE_BYTE_WATCHDOG` set to `1` and `RYUZI_BYTE_STREAM_IDLE_TIMEOUT_MS` to `8000`) the row `∷ API Error: The response stopped arriving. The response above may be incomplete.` is drawn, one request is recorded and none follows. Verify: a test at the interactive seam compares both fixtures, advancing a test clock over the recorded holds (45 s, 55 s and 300 s) instead of waiting for them, with the row at 45.26 to 45.38 s and the second request at 300.02 to 300.05 s after the request or the event.
- [ ] AC2 The reference's behaviour for these seven variables is recorded as a fixture beside the existing ones, with the time at which the client closes the stream and what it does next: `API_FORCE_IDLE_TIMEOUT`, `CLAUDE_BYTE_STREAM_IDLE_TIMEOUT_MS`, `CLAUDE_ENABLE_BYTE_WATCHDOG`, `CLAUDE_ENABLE_STREAM_WATCHDOG`, `CLAUDE_SLOW_FIRST_BYTE_MS`, `CLAUDE_STREAM_FIRST_BYTE_TIMEOUT_MS` and `CLAUDE_STREAM_IDLE_TIMEOUT_MS`. Each numeric variable is set to a value below, at and above the reference's clamp (10000 to 1800000 ms for the byte-stream idle and first-byte timeouts, `chunk-vxc4zt44.js`) and to an invalid value, each switch to `1` and to `0`, with the stream held before `message_start`. Three more cases have no variable set: a response head that never comes, a stream that sends only pings before `message_start`, and one that sends only pings after a text block. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used. The recording is made only through the harness whose rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` (print mode or a terminal, on loopback, no sign-in, nothing read from the user's home).
- [ ] AC3 Given each recorded case, then the limit at which Ryuzi closes the stream and retries equals the recording, within the timing ranges that the fixtures record. The test sets each variable as `RYUZI_<X>` (`API_FORCE_IDLE_TIMEOUT` keeps its name, because it has no product prefix), and Ryuzi never reads the `CLAUDE_` names (ADR 0004). Verify: a test at the executable seam compares the fixtures, advancing a test clock where the limit is longer than 10 s.
- [ ] AC4 Given a print Turn held before `message_start` past the shortest limit that AC2 records as accepted, then the retry goes to the same destination with a byte-identical request. Verify: a test at the executable seam asserts the requests the mock Provider received.
- [ ] AC5 Given a base URL of the user's own and a response head that never comes, then the wait ends at the recorded limit, about 300 s, and with `RYUZI_STREAM_IDLE_TIMEOUT_MS` raised at that value, and the same request goes out again as recorded. Given the Provider's own server, then its first-byte window stays as it is. Verify: a test at the executable seam with a test clock, and the unit test `a_request_waits_as_long_as_the_comparators_watchdogs_allow` with the new number.
- [ ] AC6 Given a stream that sends only pings, then Ryuzi waits or closes it as the recording shows, before and after content. Verify: a test at the executable seam with a test clock compares both cases.
- [ ] AC7 The ledger row of R13 in `ledger.md` has the state `delivered` with the new test as proof and no gap, or names only the Bedrock variable and the idle limit after response content as its gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/stall-row.
Touches shared: the spinner row (one label) and the stream reader (the idle limit). `spinner_row_held_before_the_first_event` in `apps/cli/tests/terminal_spinner.rs` compares only the spinner's text after 45 s until this ticket lands. From then on it compares the row's place and the tip row too, and f02-terminal-interaction R24 loses that part of its gap.
Out of scope: the request timeout (09), the retry waits (R22, delivered), `CLAUDE_ENABLE_BYTE_WATCHDOG_BEDROCK` (it applies to a Bedrock destination only, which Ryuzi has no Provider for and the harness cannot reach without a credential), and the idle limit after response content has streamed, where the reference sends the request again without streaming and ADR 0009 leaves that out.

## Hints (may be stale)

The reference's messages are in `chunk-d6s07s7y.js` and `chunk-apeq4vjx.js`.

## Open questions

None.
