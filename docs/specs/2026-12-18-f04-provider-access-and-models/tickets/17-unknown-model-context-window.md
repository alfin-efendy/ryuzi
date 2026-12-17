---
id: f04-provider-access-and-models/17
type: story
title: "An unknown Model gets an assumed context window and the 1M window can be turned off"
status: ready-for-agent
blocked_by: []
covers: [R30]
areas: [selection/context-window]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: An unknown Model gets an assumed context window and the 1M window can be turned off

## Outcome

A Model the build does not know is given an assumed context window with the recorded warning, and the 1M context window can be turned off. Demo path: run `ryuzi -p --model` with an unknown ID and read stderr.

## Why

Row R30 is measured: `tests/fixtures/selection/print-model-alias-and-unknown.json` records the warning, and Ryuzi writes none and reads neither variable. Spec: f04-provider-access-and-models R30.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/selection/print-model-alias-and-unknown.json`, when Ryuzi runs with an unknown Model, then the warning and the assumed window equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given the variable that turns the 1M window off, when a Model with the window runs, then the window is the recorded smaller one. Verify: a test at the executable seam, after the reference's behaviour is recorded as a fixture by the measuring rules of `AGENTS.md`.
- [ ] AC3 The ledger row of R30 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider.

## Scope

Owns: selection/context-window.
Touches shared: none.
Out of scope: the context meter (F07).

## Open questions

None.
