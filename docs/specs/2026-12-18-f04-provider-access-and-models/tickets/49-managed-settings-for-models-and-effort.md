---
id: f04-provider-access-and-models/49
type: story
title: "Managed settings block Models and lock the effort level"
status: draft
blocked_by: [18, 21]
covers: [R28, R71]
areas: [selection/managed-restrictions]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 49: Managed settings block Models and lock the effort level

## Outcome

An administrator's managed settings block Models for good with `deniedModels`, match the allowlist exactly with `availableModelsMatch`, and fix the effort level with `lockedEffortLevel`. Demo path: place a managed settings file with `"lockedEffortLevel": "medium"`, run `/effort high`, and see that the level stays.

## Why

These keys are read from managed settings only, so no user setting can show them. `deniedModels` and `availableModelsMatch` are part of R28 (`chunk-w5hzhzjk.js`: "Read from managed settings only."). `lockedEffortLevel` is new in 2.1.340 (changelog: "so admins can lock the effort level for their organization"). Spec: f04-provider-access-and-models R28, R71.

What the reference's own texts fix:

- `deniedModels` blocks a Model even when `availableModels` allows it. A family alias blocks the family. An ID blocks that version in every spelling: dates, `-fast` and Provider prefixes do not count. `best`, `opusplan` and `default` are ignored. The Default row steps down past a blocked Model, and without one to step down to the program does not start. It also holds for hooks and helper requests that pick their own Model.
- `availableModelsMatch` is `prefix` (the default) or `exact`. With `exact`, `claude-opus-5` allows Opus 5 with its dated and `-fast` IDs and not Opus 5.5.
- `lockedEffortLevel` comes before the caps and before what the Model supports, and a client offers no other level (strings 2.1.358).

## Interfaces

Consumes (exists at this ticket's base):
- The one check whether a Model may be selected, which takes a list of entries and a Model ID (from 18).
- The effort level of a Session from every source, with the cap of `maxEffortLevel` (from 21).
- The managed settings file as the highest source, which f09-settings-and-policy/26 builds. It is a ticket of another spec.
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded in the disposable container of ADR 0078 with the Linux build of 2.1.358: `deniedModels` with a family, an ID, a dated ID and a list that leaves no Model; `availableModelsMatch` `exact` beside `availableModels`; `modelPicker` in the managed file and in user settings at once; and `lockedEffortLevel` with `--effort`, `/effort <level>`, `/effort`, the effort variable, `ultrathink` and a saved level, each in print mode where it has one and in the shell at 120x40. Verify: manual: the new fixture tests/fixtures/selection/managed-model-and-effort-keys.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given `deniedModels`, when a blocked Model is chosen in the picker, by `/model`, by `--model`, by an agent file, a hook or a fallback list, then it is refused with the recorded text and no request names it. Verify: a test for each way at the terminal or the executable seam.
- [ ] AC3 Given `availableModelsMatch` `exact`, then the entries allow what the recording shows and nothing longer. Verify: a unit test of the check, and a print-mode test.
- [ ] AC4 Given `lockedEffortLevel`, then every request of the Session, its sub-agents and its workflows carries that level, no option, variable, panel or saved level changes it, and the recorded text says so. Where the Model lacks the level, the request carries what the recording shows. Verify: a test at the recording endpoint for each source.
- [ ] AC5 Given one of the keys in a user, project, local or `--settings` file, then it has no effect. Verify: a test for each file.
- [ ] AC6 The ledger rows of R28 and R71 name the new tests as proof. Their gaps say only which Windows location of the managed file is not measured (product-parity/D35). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), 120x40, observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. Options are observed at AS1 and the requests at AS3. The managed file of a test lies in the folder that f09-settings-and-policy/26 gives its tests.

## Scope

Owns: selection/managed-restrictions.
Touches shared: the check of 18 and the effort clamp of 21.
Out of scope: how the managed file is found and read (F09), and an organization's caps that a vendor's service sends (ADR 0016).

## Open questions

- The managed settings file is built by f09-settings-and-policy/26, a ticket of another spec that is ready and not done. Nothing else is open. Recommendation: start this ticket when 26 is done.
