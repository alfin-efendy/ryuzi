---
id: f04-provider-access-and-models/20
type: story
title: "The Effort panel and the saved effort match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R34, R36]
areas: [effort/panel-fixtures]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: The Effort panel and the saved effort match their recordings

## Outcome

The Effort panel's levels and Ultracode row, and the effort restored after a Model change and a relaunch, equal the recordings. Demo path: open `/effort`, then save a Model and relaunch.

## Why

Rows R34 and R36 are partial: `tests/fixtures/selection/effort-levels-and-ultracode-120x40.json` and `tests/fixtures/selection/relaunch-after-model-effort-save-120x40.json` are compared by no test. Spec: f04-provider-access-and-models R34, R36.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/selection/effort-levels-and-ultracode-120x40.json`, when replayed, then the cells equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/selection/relaunch-after-model-effort-save-120x40.json`, when replayed, then the first screen after the relaunch equals the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 The ledger rows of R34 and R36 name the new tests as proof and have no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent.

## Scope

Owns: effort/panel-fixtures.
Touches shared: `apps/cli/src/adapters/input/tui/tests/effort_panel.rs` and `model_picker.rs` (new cases).
Out of scope: the keybinding actions of the panels (F02).

## Open questions

None.
