---
id: f05-turns-and-streaming/08
type: story
title: "The non-streaming request after stream cuts matches its fixtures"
status: ready-for-agent
blocked_by: []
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

After repeated stream cuts, or a reset before `message_stop` with a block still open, the request is sent once more without streaming to the same destination. `CLAUDE_CODE_DISABLE_NONSTREAMING_FALLBACK` and `CLAUDE_CODE_NONSTREAMING_TIMEOUT_RETRIES` change it as the reference does. Demo path: run the new tests and see each recorded request sequence pass.

## Why

Two fixtures are compared by no test, and Ryuzi reads neither variable. Spec: f05-turns-and-streaming R11.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/connection-reset-non-streaming-fallback.json` and `tests/fixtures/print/nonstreaming-switch.json`, when each recorded cut runs, then the request sequence (streaming, then without streaming, all to the same destination) and the output equal the recordings. Verify: a test at the executable seam compares both fixtures.
- [ ] AC2 The reference's behaviour for `CLAUDE_CODE_DISABLE_NONSTREAMING_FALLBACK` set, and `CLAUDE_CODE_NONSTREAMING_TIMEOUT_RETRIES` set to a value and to an invalid value, with the requests that follow a cut is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 Given each recorded setting of the two variables, then the requests sent and the result equal the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 Given the request without streaming, then no request goes to another Provider or destination. Verify: the same tests assert the destination of every request the mock Provider received.
- [ ] AC5 The ledger row of R11 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received.

## Scope

Owns: turn/non-streaming-fallback.
Touches shared: the request sender (the streaming flag).
Out of scope: a cut after the response started (R10, delivered; ADR 0009).

## Hints (may be stale)

The existing test is `apps/cli/tests/stream_json.rs::a_cut_after_the_status_line_is_retried_and_then_sent_once_without_streaming`.

## Open questions

None.
