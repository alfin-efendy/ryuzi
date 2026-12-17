---
id: f05-turns-and-streaming/14
type: story
title: "Queued prompts match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R20]
areas: [turn/queued-prompts]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: Queued prompts match their fixtures

## Outcome

A prompt submitted while a Turn runs or waits to retry is queued, joined, moved back with Up and sent at once, as the three fixtures record. Demo path: run the new terminal tests and see each recorded frame pass.

## Why

Three fixtures are compared by no test. Spec: f05-turns-and-streaming R20.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/terminal/queued-prompt-120x40.json`, when prompts are queued under a running Turn, then the frames and the joined user message of the next request equal the recording. Verify: a test at the interactive seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/terminal/queued-input-during-529-wait-120x40.json` and `tests/fixtures/terminal/queued-retry-keys-120x40.json`, when a prompt is queued during a retry wait and the retry keys are pressed, then the frames equal the recordings. Verify: a test at the interactive seam compares both fixtures.
- [ ] AC3 The ledger row of R20 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/queued-prompts.
Touches shared: none.
Out of scope: the key bindings (F02).

## Hints (may be stale)

The existing tests are `apps/cli/tests/terminal_waiting.rs::waiting_keys_s_send_now` and the waiting tests in `apps/cli/src/adapters/input/tui/tests.rs`.

## Open questions

None.
