---
id: f03-command-and-mention-discovery/04
type: story
title: "Unknown command notices and masked arguments match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R7]
areas: [discovery/unknown-command]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Unknown command notices and masked arguments match their recordings

## Outcome

Submitting an unknown name draws the recorded notices, with the arguments masked and wrapped as recorded. Demo path: submit `/hepl secret-text` and compare the transcript with the recording.

## Why

Row R7 is partial: the masking, history and exact wrap fixtures are not compared. Spec: f03-command-and-mention-discovery R7.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/slash-args-masking-and-history-120x40.json`, when replayed, then the notices, the masked arguments and the history line equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/discovery/notice-exact-wrap-120x40.json`, when replayed, then the notice rows wrap exactly as recorded. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 The ledger row of R7 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/unknown-command.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: the lone `/` row (R8, delivered) and hidden commands (R9, delivered).

## Hints (may be stale)

The masking is `crates/ryuzi-engine/src/domain/secret.rs`.

## Open questions

None.
