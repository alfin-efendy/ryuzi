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

A stream whose frames are damaged fails the request instead of running a tool on incomplete input, unless `CLAUDE_CODE_DISABLE_STREAM_DAMAGE_CHECK` turns the check off. `API_TIMEOUT_MS` sets the request timeout, and a request that times out fails with `Request timed out`. Demo path: run a print Turn against a mock reply with a damaged frame and read the failure.

## Why

Nothing records either behaviour, and Ryuzi reads neither variable. Spec: f05-turns-and-streaming R12, R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a stream with a damaged frame, with and without `CLAUDE_CODE_DISABLE_STREAM_DAMAGE_CHECK`, in print and interactive mode is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded damaged stream, then the output, the requests sent, whether a tool ran and the exit status equal the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC3 The reference's behaviour for `API_TIMEOUT_MS` set to a short value and to an invalid value, against a Provider that answers late is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given each recorded value of `API_TIMEOUT_MS`, then the failure message `Request timed out`, the retries and the exit status equal the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC5 The ledger rows of R12 and R14 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/stream-damage-and-timeout.
Touches shared: the stream reader and the request sender (one timeout).
Out of scope: the idle limit and the stall row (10).

## Hints (may be stale)

The reference's messages are `Stream failed as damaged` and `Request timed out` in chunk-apeq4vjx.js.

## Open questions

None.
