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

The levels that `/effort` sets by argument, and the effort restored after a Model change and a relaunch, equal the recordings. Demo path: run `/effort high` and a prompt, then save a Model with an effort in `/model` and relaunch.

## Why

Rows R34 and R36 are partial. Of `tests/fixtures/selection/effort-levels-and-ultracode-120x40.json`, the case "panel keys" is already replayed (`apps/cli/src/adapters/input/tui/tests/effort_panel.rs`), and the case "arguments" is not. `tests/fixtures/selection/relaunch-after-model-effort-save-120x40.json` is compared by no test. The Ultracode steps of the recording are not compared here: Ultracode starts workflow orchestration, which f12-background-and-delegated-work R70 owns, `/effort ultracode` included. Spec: f04-provider-access-and-models R34, R36.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the case "arguments" of `effort-levels-and-ultracode-120x40.json`, when `/effort medium`, `/effort high` and `/effort xhigh` are submitted in turn, then each step equals the recording in the header row (`with <level> effort`, also for the default level), the result row (`Set effort level to <level> (saved as your default for new sessions): <description>`), the start-up effort notice, and the saved `effortLevel` of the Model in effect under `modelSettings` in the user's settings (compared as parsed JSON). Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given the prompt after the three arguments, then the turn request carries `output_config.effort` `xhigh` for the Active Model. Verify: a test at the terminal seam with the mock Provider recording the request. The session-naming request and the history of command records that the recording lists are not compared (ADR 0007, ADR 0013).
- [ ] AC3 Given `relaunch-after-model-effort-save-120x40.json`, when `/model` saves a Model with the effort `high` and the shell is launched again with the same profile, then the first frame shows the Model with `with high effort` and the notice `● high · /effort`, the picker checks that Model with `● High effort` and no `(default)`, the turn goes to that Model with `output_config.effort` `high`, and the second launch writes no settings. Verify: a test at the terminal seam compares the fixture's two launches. The Model is named by its ID where the recording shows a catalog label (ADR 0001).
- [ ] AC4 The ledger rows of R34 and R36 name the new tests as proof, and R34's names f12-background-and-delegated-work R70 for the Ultracode level. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent.

## Scope

Owns: effort/panel-fixtures.
Touches shared: `apps/cli/src/adapters/input/tui/tests/effort_panel.rs` and `model_picker.rs` (new cases).
Out of scope: the keybinding actions of the panels (F02), Ultracode (f12-background-and-delegated-work R70), the case "panel keys" (already compared), and the effort option, its variable and the cap (21).

## Open questions

None.
