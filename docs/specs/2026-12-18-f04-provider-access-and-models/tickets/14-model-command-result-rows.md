---
id: f04-provider-access-and-models/14
type: story
title: "/model with an ID writes the recorded check and result rows"
status: ready-for-agent
blocked_by: []
covers: [R25]
areas: [selection/model-command]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: /model with an ID writes the recorded check and result rows

## Outcome

`/model <id>` checks the ID with a one-token request and writes the "Set model to" rows as recorded. Demo path: run `/model` with an ID against the mock Provider and compare the cells with the fixture.

## Why

Row R25 is partial: `tests/fixtures/selection/model-command-result-rows-120x40.json` is compared by no test. Spec: f04-provider-access-and-models R25.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/selection/model-command-result-rows-120x40.json`, when replayed, then the one-token check request and the result rows equal the recording. Verify: a test at the terminal seam compares the fixture, with the mock Provider recording the request.
- [ ] AC2 The ledger row of R25 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent.

## Scope

Owns: selection/model-command.
Touches shared: `apps/cli/src/adapters/input/tui/tests.rs` (new case).
Out of scope: the picker (delivered, R24).

## Open questions

None.
