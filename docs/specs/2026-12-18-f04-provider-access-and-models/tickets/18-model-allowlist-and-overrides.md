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
- `enforceAvailableModels` constrains the Default row too. When the default Model is not listed, Default becomes the Model that it replaced as default, if that one is listed, and else the first listed entry (changelog 2.1.354, cases `p-previous-opus-enforced`, `p-no-default-enforced`).
- `modelPicker` holds `options`, an ordered list of rows with `model`, `label`, `description` and `behavesAs`, and `replaceBuiltInOptions`, which leaves only the Default row and these rows. It is read from managed, `--settings` and user settings and never from a project file, and the highest source that has it wins whole. `availableModels` still applies to its rows. Since 2.1.345 a row for `opusplan` is shown (changelog 2.1.345).

## Interfaces

Consumes (exists at this ticket's base):
- The Model picker, `/model <id>`, `--model` and the one resolver behind them (existing, ADR 0036).
- The settings reader with its sources and their order (existing).
Produces (exact, because 49 builds on it):
- The one check whether a Model may be selected, which takes a list of entries and a Model ID.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/selection/model-restrictions-120x40.json holds the three keys in the picker, with `/model <id>` and with `-p --model`, for each form of entry and of row, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given `availableModels`, when a Model is selected in the picker or by `/model <id>`, then it is accepted or refused as recorded, a refused one is named in the recorded text, the selection does not change and no request is sent. Given a refused Model from `--model`, a saved setting or a variable, then the run goes on with the Default Model as recorded: the shell and the text output of `-p` name both Models, `stream-json` holds a record, `json` output holds nothing, and the exit status is 0. Verify: a test per entry form at the terminal and the executable seams compares the fixture.
- [ ] AC3 Given `enforceAvailableModels`, then the Default row resolves as recorded, and without a default Model of the user's there is no Default row to resolve (ADR 0020). Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 Given `modelPicker`, then the rows, their order, titles and subtitles equal the recording, a row with `behavesAs` sends its own ID unchanged, and the rows stand in the group of their Provider. Given the key in a project or local file, then it has no effect. Verify: a test at the terminal seam compares the fixture, and a print run compares the `model` of the request.
- [ ] AC5 Given Models of several Providers, then an entry is compared with the Model ID, and an entry of the form `<provider-id>::<model-id>` names that Provider's Model alone (ADR 0036). Verify: a unit test of the check with one ID that two Providers list.
- [ ] AC6 The ledger row of R28 names the new tests as proof, and its gap names only the keys that 49 builds. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. `--model` is observed at AS1 and the request at AS3.

## Edge cases to pin

- A Combo that holds a Model which the list does not allow is refused as a whole when it is selected, and names that Model.
- A refused `/model <id>` reads `Model 'sonnet' is not available. Your organization restricts model selection.` (case `t-alias`). A refused start reads `Model "haiku" is restricted by your organization's settings. Using claude-opus-5-6 instead.` (cases `t-launch-refused`, `p-alias-refused-text`). The reference names an organization also when the user's own settings hold the list.
- An alias whose own default is not listed goes to a listed Model of its family: `--model sonnet` sends `claude-sonnet-4-6` when only that ID is listed (case `p-full-id`).
- Without `enforceAvailableModels` the Default row keeps its Model, also when the list does not hold it (case `t-no-default`). With it, the row of a replaced default reads `Set by your organization` (case `t-no-default-enforced`).
- A listed ID adds a picker row of its own, such as `Sonnet 4.6` or `Opus 5`. An entry with a path adds no row (cases `t-full-id`, `t-prefix`, `t-path`).
- A `modelPicker` row without `label` takes the Model's name and `Custom model (<id>)`. A row without `model` is skipped with a settings warning at start, and of two rows with one ID the first stands (case `t-picker-bad-rows`). An empty `options` list changes nothing, also with `replaceBuiltInOptions` (case `t-picker-empty-options`).
- With `replaceBuiltInOptions`, `/model <id>` still accepts a Model outside the rows (case `t-picker-replaced-switch-outside`).
- `availableModels` from a project file applies too, and its entries are added to the user's (cases `t-list-in-project`, `t-list-user-and-project`).
- The names of the variables and of the reference's own Models in a recorded text are read as ADR 0003 and ADR 0004 say.

## Scope

Owns: selection/model-restrictions.
Touches shared: the settings reader (`crates/ryuzi-engine/src/adapters/output/settings.rs`, key reads) and the Model resolver.
Out of scope: `availableModelsMatch`, `deniedModels` and the managed source of `modelPicker`, which are read from managed settings only (49); `modelOverrides`, which gives the IDs of a cloud platform (deferred with R17); the settings sources and policy (F09); and the default-Model variables (15).

## Open questions

None.
