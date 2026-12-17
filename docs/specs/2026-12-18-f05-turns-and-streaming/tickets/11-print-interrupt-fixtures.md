---
id: f05-turns-and-streaming/11
type: story
title: "Print interrupts before the first event, in a retry wait and in a tool call match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R16]
areas: [turn/print-interrupt]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: Print interrupts before the first event, in a retry wait and in a tool call match their fixtures

## Outcome

Ctrl+C in print mode before the first delta, during a retry wait and during a tool call ends the Turn as the recordings show, in text and in json. Demo path: run the new test of `tests/fixtures/print/ctrl-c-on-console.json` and see each recorded case pass.

## Why

The console recording and one variant are compared by no test, and one fixture waits for partial messages. Spec: f05-turns-and-streaming R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/ctrl-c-on-console.json`, when Ctrl+C arrives before the first delta and during a retry wait, in text and in json, then the output, the requests sent and the exit status equal the recording. Verify: a test on a pseudo console compares the fixture.
- [ ] AC2 Given the during-tool-call variant of `tests/fixtures/print/interrupt-text-output.json`, when Ctrl+C arrives while a tool runs, then the output, the requests sent and the exit status equal the recording. Verify: a test on a pseudo console compares the fixture.
- [ ] AC3 The ledger row of R16 in `ledger.md` has the state `delivered` once f01/R24 delivers partial messages, and until then names `tests/fixtures/print/stream-json-partial-interrupt.json` as its only gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The Ctrl+C is sent on a pseudo console.

## Scope

Owns: turn/print-interrupt.
Touches shared: none.
Out of scope: the partial-messages record (f01/R24) and the interactive Esc (12, 13).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/print_interrupt.rs`.

## Open questions

None.
