---
id: f05-turns-and-streaming/13
type: story
title: "Esc during a running tool matches its fixture"
status: ready-for-agent
blocked_by: []
covers: [R19]
areas: [turn/esc-tool]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: Esc during a running tool matches its fixture

## Outcome

Esc while a tool runs ends the tool's process tree, a shell that resists interrupt included, as `tests/fixtures/terminal/interrupt-resistant-shell-120x40.json` records. Demo path: run the new terminal test and see the recorded frames pass.

## Why

The fixture is compared by no test. Spec: f05-turns-and-streaming R19.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/terminal/interrupt-resistant-shell-120x40.json`, when Esc is pressed while a shell that resists interrupt runs, then the process tree ends, the call shows no result and the interruption row, and the frames equal the recording. Verify: a test at the interactive seam compares the fixture.
- [ ] AC2 Given the same fixture, then no request is sent after the Esc, and the next request carries the tool use with an error result. Verify: the same test asserts the requests the mock Provider received.
- [ ] AC3 The ledger row of R19 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/esc-tool.
Touches shared: none.
Out of scope: the tool's own permission and result display (F08).

## Hints (may be stale)

The existing test is `apps/cli/src/adapters/input/tui/tests.rs::esc_during_a_running_call_ends_it_and_records_no_result`.

## Open questions

None.
