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

A stream whose frames are damaged fails the request instead of running a tool on incomplete input, unless `RYUZI_DISABLE_STREAM_DAMAGE_CHECK` (the reference's `CLAUDE_CODE_DISABLE_STREAM_DAMAGE_CHECK`, renamed by ADR 0004) turns the check off. `API_TIMEOUT_MS`, which keeps its name because it has no product prefix (ADR 0004), sets the request timeout, and a request that times out fails with `Request timed out`. Demo path: run a print Turn against a mock reply with a damaged frame and read the failure.

## Why

Nothing records either behaviour, and Ryuzi reads neither variable. Spec: f05-turns-and-streaming R12, R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 08 builds on it):
- `API_TIMEOUT_MS` sets the request timeout, and a request that times out fails with `Request timed out` (R14)

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a stream with one damaged frame is recorded as a fixture beside the existing ones, in print and in interactive mode. There is one case for each of the four damage reasons that the reference's frame check names (`damaged_line`, `quoted_name`, `nameless_event` and `name_one_letter_off`, `chunk-vxc4zt44.js`, function `Pm`), placed after the first `content_block_start` and, as a second case, before it, with `CLAUDE_CODE_DISABLE_STREAM_DAMAGE_CHECK` unset, set to `1` and set to `0`. The reference reads `1`, `true`, `yes` and `on` as turning the check off (`chunk-vxc4zt44.js`). Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used. The recording is made only through the harness whose rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` (print mode or a terminal, on loopback, no sign-in, nothing read from the user's home).
- [ ] AC2 Given each recorded damaged stream, then the output, the requests sent, whether a tool ran and the exit status equal the recording. Where the recording shows a request sent after response content had streamed, Ryuzi sends none (ADR 0009) and ends the Turn once as `apps/cli/tests/stream_json.rs::a_stream_cut_after_its_response_started_ends_the_turn_once` ends it. The test sets the variable as `RYUZI_DISABLE_STREAM_DAMAGE_CHECK`, and Ryuzi never reads `CLAUDE_CODE_DISABLE_STREAM_DAMAGE_CHECK`. Verify: a test at the executable seam compares the fixtures.
- [ ] AC3 The reference's behaviour for `API_TIMEOUT_MS` set to a short value, to `0` and to an invalid value, and unset, against a Provider that answers late, is recorded as a fixture beside the existing ones, with the failure message and the number of requests. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used. The recording is made through the same harness as AC1.
- [ ] AC4 Given each recorded value of `API_TIMEOUT_MS`, then the failure message that opens with `Request timed out`, the retries and the exit status equal the recording. A variable named in the message is named as Ryuzi reads it (`RYUZI_STREAM_FIRST_BYTE_TIMEOUT_MS` where the recording names `CLAUDE_STREAM_FIRST_BYTE_TIMEOUT_MS`, ADR 0004). Verify: a test at the executable seam compares the fixtures.
- [ ] AC5 The ledger rows of R12 and R14 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/stream-damage-and-timeout.
Touches shared: the stream reader and the request sender (one timeout).
Out of scope: the idle limit and the stall row (10).

## Hints (may be stale)

The reference's messages are `Stream failed as damaged` and `Request timed out` in `chunk-apeq4vjx.js`.

## Open questions

None.
