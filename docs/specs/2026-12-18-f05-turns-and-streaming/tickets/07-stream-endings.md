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

A stream that ends around `message_delta`, or is cut after a block has stopped, ends the Turn as every recorded ending shows, in print and interactively. Demo path: run the new tests of the four fixtures and see each ending pass.

## Why

Four fixtures are compared by no test. Spec: f05-turns-and-streaming R9.

## Interfaces

Consumes (exists at this ticket's base):
- The test that compares `tests/fixtures/terminal/interactive-stream-endings-120x40.json` (from 02)
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/stream-endings-around-message-delta.json`, when each recorded ending runs, then stdout, the requests sent and the exit status equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/print/continuation-cut-twice.json`, when the stream is cut twice at `content_block_stop`, then the continuing streaming requests and the output equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/print/cut-thinking-or-tool.json`, when a stream is cut inside a thinking block or a tool-use block, then the output, the requests and the exit status equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 Given `tests/fixtures/terminal/interactive-stream-endings-120x40.json`, when each ending runs, then the row `Connection lost mid-response. The response above may be incomplete.` appears where recorded. Verify: the test of 02 is extended for the connection-lost row and compares the fixture.
- [ ] AC5 The ledger row of R9 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/stream-endings.
Touches shared: the test of 02 that compares the interactive endings fixture.
Out of scope: the completion row (02), and a cut after the response started (R10, delivered).

## Hints (may be stale)

The existing test is `apps/cli/tests/stream_json.rs::a_stream_that_ends_after_its_stop_reason_completes_the_turn`.

## Open questions

None.
