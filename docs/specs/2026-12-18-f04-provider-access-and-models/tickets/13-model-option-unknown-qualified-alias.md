---
id: f04-provider-access-and-models/13
type: story
title: "--model with an unknown qualified alias matches its recording"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [selection/model-option]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: --model with an unknown qualified alias matches its recording

## Outcome

The shell launched with `--model` naming an unknown Provider and alias opens as recorded and refuses a prompt. Demo path: launch with the option and compare the cells with the fixture.

## Why

Row R22 is partial: `tests/fixtures/selection/launch-model-unknown-qualified-alias-120x40.json` is compared by no test. Spec: f04-provider-access-and-models R22.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/selection/launch-model-unknown-qualified-alias-120x40.json`, when replayed, then the cells equal the recording and no request is sent. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 The ledger row of R22 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent.

## Scope

Owns: selection/model-option.
Touches shared: `apps/cli/tests/terminal_model.rs` (new case).
Out of scope: the one resolver itself (delivered, R49).

## Open questions

None.
