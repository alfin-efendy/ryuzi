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

A main request whose stream writes no event for 45 s shows `Waiting for API response · will retry in …`, and after the idle limit the client closes the stream and retries. The idle, first-byte and watchdog variables set the limits as the reference does. Demo path: run the new terminal tests and see the two recorded stall frames pass.

## Why

Two fixtures record the stall row, and Ryuzi draws no row and keeps its own fixed idle limit. Spec: f05-turns-and-streaming R13.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/terminal/stall-row-120x40.json` and `tests/fixtures/terminal/stall-after-block-120x40.json`, when a stream stalls, then the stall row and its countdown appear in the recorded frames. Verify: a test at the interactive seam compares both fixtures, with the stall limits set short.
- [ ] AC2 The reference's behaviour for each idle, first-byte and watchdog variable set to a short value, with the time at which the client closes the stream and retries is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 Given each recorded variable, then the limit at which Ryuzi closes the stream and retries equals the recording, within the timing ranges of the testing decisions. Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 Given a stalled print Turn, then the retry goes to the same destination with a byte-identical request. Verify: a test at the executable seam asserts the requests the mock Provider received.
- [ ] AC5 The ledger row of R13 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/stall-row.
Touches shared: the spinner row (one label) and the stream reader (the idle limit).
Out of scope: the request timeout (09) and the retry waits (R22, delivered).

## Hints (may be stale)

The reference's messages are in chunk-d6s07s7y.js and chunk-apeq4vjx.js.

## Open questions

None.
