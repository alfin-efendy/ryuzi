---
id: f01-cli-and-print/10
type: story
title: "Print writes stream_event records for partial messages"
status: ready-for-agent
blocked_by: []
covers: [R24]
areas: [print/partial-messages]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: Print writes stream_event records for partial messages

## Outcome

`--include-partial-messages` writes the `stream_event` records of the partial chunks of a reply as they arrive, and is no longer refused. Demo path: run `ryuzi -p --output-format stream-json --verbose --include-partial-messages` against the mock Provider.

## Why

Three fixtures record it, and Ryuzi refuses the option. Spec: f01-cli-and-print R24.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/stream-json-partial-messages.json`, when its recorded text run executes with the option, then the `stream_event` records equal the recording in type, keys and order. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/print/stream-json-partial-interrupt.json`, when the recorded run is interrupted, then the records equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/print/stream-json-partial-thinking-and-tool.json`, when the recorded run with thinking and a tool call executes, then the records equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 Given the option, when `ryuzi -p --include-partial-messages` runs, then it does not end in `ryuzi: unsupported invocation`. Verify: a test at the executable seam.
- [ ] AC5 The ledger row of R24 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: print/partial-messages.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: the other records of the stream (11 to 23).

## Hints (may be stale)

The reference option is declared in chunk-ht86dyvc.js.

## Open questions

None.
