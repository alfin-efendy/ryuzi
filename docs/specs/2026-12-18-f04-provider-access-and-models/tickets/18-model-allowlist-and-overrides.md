---
id: f04-provider-access-and-models/18
type: story
title: "Settings restrict and reorder the Models a user can select"
status: draft
blocked_by: [10]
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

`availableModels`, `availableModelsMatch`, `enforceAvailableModels`, `deniedModels`, `modelPicker` and `modelOverrides` restrict and reorder the Models. Demo path: set `availableModels` and open `/model`.

## Why

Row R28 is unmeasured: nothing records these keys, and Ryuzi accepts them as known keys only (`crates/ryuzi-engine/src/adapters/output/settings.rs`). Spec: f04-provider-access-and-models R28.

What the reference's own key descriptions fix (`chunk-w5hzhzjk.js`):
- `availableModels` lists the Models a user can select, as family aliases (`opus`), version prefixes (`claude-opus-5` also allows `claude-opus-5-5`) and full IDs. Unset means all, and an empty array means only the default Model.
- `availableModelsMatch` is `prefix` (the default) or `exact`.
- `enforceAvailableModels` makes the Default row resolve to the first allowed entry when the default is not allowed.
- `deniedModels` blocks Models even when `availableModels` allows them, and is read from managed settings only.
- `modelPicker` (`options`, `replaceBuiltInOptions`) sets the rows of `/model`, and is honoured from managed, `--settings` and user settings, not from a project file.
- `modelOverrides` maps an Anthropic Model ID to a platform's Model ID (a Bedrock ARN, for example), which is why this ticket waits for 10.

## Interfaces

Consumes (exists at this ticket's base):
- The selection of a cloud platform by its variable and its credentials, region and endpoint, as the recordings hold them (from 10)
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each key (allowlist and match rule, enforced default, denylist, picker rows and per-platform overrides) is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. `deniedModels` and the managed source of `modelPicker` rest on static reading of the key descriptions, because a machine-wide managed file cannot be placed (ADR 0016). Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each key is set, then the picker, `--model` and `/model <id>` accept and refuse Models as recorded, and a refused selection sends nothing. Verify: a test per key at the terminal and executable seams compares its fixture.
- [ ] AC3 Given `modelOverrides` and a selected cloud platform, then the request carries the platform's Model ID in place of the Anthropic ID, as recorded. Verify: a test at the recording endpoint compares the fixture.
- [ ] AC4 The ledger row of R28 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. `--model` is observed at AS1 and the request at AS3.

## Scope

Owns: selection/model-restrictions.
Touches shared: the settings reader (`crates/ryuzi-engine/src/adapters/output/settings.rs`, key reads) and the Model resolver.
Out of scope: the settings sources and policy (F09), and the default-Model variables (15).

## Open questions

- What does a family alias such as `opus` match in `availableModels` and `deniedModels`, when Ryuzi has no catalog that says which Models belong to a family? Waits for an owner ruling.
- Where does `deniedModels` come from in Ryuzi, which has no managed settings tier yet (f09-settings-and-policy R27, R28)? Waits for an owner ruling on whether it is read from the user's file until then.
