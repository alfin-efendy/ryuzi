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

`availableModels`, `enforceAvailableModels` and `modelPicker` in a user's settings restrict and reorder the Models of `/model`, `/model <id>` and `--model`. Demo path: set `availableModels` to `["opus"]`, open `/model`, and see only the Opus rows.

## Why

Row R28 is unmeasured: nothing records these keys, and Ryuzi accepts them as known keys only (`crates/ryuzi-engine/src/adapters/output/settings.rs`). Spec: f04-provider-access-and-models R28.

What the reference's own key descriptions fix (`chunk-w5hzhzjk.js`):

- `availableModels` lists the Models a user can select. A family alias (`opus`) allows every ID that holds the family's word, a version prefix (`claude-opus-5`) also allows `claude-opus-5-5`, and a full ID allows itself. An entry with a path before the ID does not allow the plain ID. Unset means all, and an empty array means only the default Model.
- `enforceAvailableModels` constrains the Default row too. Since 2.1.354 it keeps the previous default when the list allows it, and only then takes the first allowed entry (changelog 2.1.354).
- `modelPicker` holds `options`, an ordered list of rows with `model`, `label`, `description` and `behavesAs`, and `replaceBuiltInOptions`, which leaves only the Default row and these rows. It is read from managed, `--settings` and user settings and never from a project file, and the highest source that has it wins whole. `availableModels` still applies to its rows. Since 2.1.345 a row for `opusplan` is shown (changelog 2.1.345).

## Interfaces

Consumes (exists at this ticket's base):
- The Model picker, `/model <id>`, `--model` and the one resolver behind them (existing, ADR 0036).
- The settings reader with its sources and their order (existing).
Produces (exact, because 49 builds on it):
- The one check whether a Model may be selected, which takes a list of entries and a Model ID.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the three keys in user settings is recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: the picker at 120x40, `/model <id>`, and `-p --model`. The cases are: a family alias, a version prefix, a full ID, an entry with a path, an empty array, a list without the default Model with and without `enforceAvailableModels`, a list that holds only the previous default, `modelPicker` with each of its members, with and without `replaceBuiltInOptions`, with a row for `opusplan`, and `modelPicker` in a project file. Verify: manual: the new fixture tests/fixtures/selection/model-restrictions-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given `availableModels`, when a Model is selected in the picker, by `/model <id>` or by `--model`, then it is accepted or refused as recorded, a refused one is named in the recorded text, the selection does not change and no request is sent. Verify: a test per entry form at the terminal and the executable seams compares the fixture.
- [ ] AC3 Given `enforceAvailableModels`, then the Default row resolves as recorded, and without a default Model of the user's there is no Default row to resolve (ADR 0020). Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 Given `modelPicker`, then the rows, their order, titles and subtitles equal the recording, a row with `behavesAs` sends its own ID unchanged, and the rows stand in the group of their Provider. Given the key in a project or local file, then it has no effect. Verify: a test at the terminal seam compares the fixture, and a print run compares the `model` of the request.
- [ ] AC5 Given Models of several Providers, then an entry is compared with the Model ID, and an entry of the form `<provider-id>::<model-id>` names that Provider's Model alone (ADR 0036). Verify: a unit test of the check with one ID that two Providers list.
- [ ] AC6 The ledger row of R28 names the new tests as proof, and its gap names only the keys that 49 builds. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. `--model` is observed at AS1 and the request at AS3.

## Edge cases to pin

- A Combo that holds a Model which the list does not allow is refused as a whole when it is selected, and names that Model.
- The names of the variables and of the reference's own Models in a recorded text are read as ADR 0003 and ADR 0004 say.

## Scope

Owns: selection/model-restrictions.
Touches shared: the settings reader (`crates/ryuzi-engine/src/adapters/output/settings.rs`, key reads) and the Model resolver.
Out of scope: `availableModelsMatch`, `deniedModels` and the managed source of `modelPicker`, which are read from managed settings only (49); `modelOverrides`, which gives the IDs of a cloud platform (deferred with R17); the settings sources and policy (F09); and the default-Model variables (15).

## Open questions

None.
