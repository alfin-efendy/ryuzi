---
id: f04-provider-access-and-models/18
type: story
title: "Settings restrict and reorder the Models a user can select"
status: ready-for-agent
blocked_by: []
covers: [R28]
areas: [selection/model-restrictions]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: Settings restrict and reorder the Models a user can select

## Outcome

An allowlist and its match rule, a denylist, the enforced default, the picker's rows and per-platform Model ID overrides restrict and reorder the Models. Demo path: set `availableModels` and open `/model`.

## Why

Row R28 is unmeasured: nothing records these keys, and Ryuzi accepts them as known keys only. Spec: f04-provider-access-and-models R28.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each key (allowlist and match rule, denylist, enforced default, picker rows, per-platform overrides) is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each key is set, then the picker, `--model` and `/model <id>` accept and refuse Models as recorded. Verify: a test per key at the terminal and executable seams compares its fixture.
- [ ] AC3 The ledger row of R28 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. `--model` is observed at AS1.

## Scope

Owns: selection/model-restrictions.
Touches shared: the settings reader (`crates/ryuzi-engine/src/adapters/output/settings.rs`, key reads) and the Model resolver.
Out of scope: the settings sources and policy (F09), and the default-Model variables (15).

## Open questions

None.
