---
id: f04-provider-access-and-models/15
type: story
title: "The default-Model variables remap the aliases and the picker"
status: ready-for-agent
blocked_by: []
covers: [R26]
areas: [selection/default-model-variables]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: The default-Model variables remap the aliases and the picker

## Outcome

The default-Model variables remap the aliases and the picker's rows, with their names and descriptions, and add one custom Model option. Demo path: set a variable and open `/model`.

## Why

Row R26 is measured: the fixture records the variables for the session-naming request only, and Ryuzi reads none of them. Spec: f04-provider-access-and-models R26 and its anti-goal (no invented Model ID).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because another ticket builds on it):
- The reading of the default-Model variables as aliases and picker rows, as the recordings hold them

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the picker and the aliases under each default-Model variable, with its name and description variables and the custom Model option is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each variable is set, then the aliases resolve and the picker's rows equal the recordings, and no Model ID is invented. Verify: a test at the terminal seam compares each fixture, and a print-mode test compares the resolved ID.
- [ ] AC3 The ledger row of R26 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The resolved ID is observed at AS3.

## Scope

Owns: selection/default-model-variables.
Touches shared: the Model resolver (`crates/ryuzi-engine/src/domain/model.rs`, one source of aliases).
Out of scope: the allowlist and the denylist (18).

## Open questions

None.
