---
id: f11-peer-and-control-protocols/36
type: story
title: "The client changes the Model, thinking and proactivity and lists Models"
status: ready-for-agent
blocked_by: [02]
covers: [R45]
areas: [control/model]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: The client changes the Model, thinking and proactivity and lists Models

## Outcome

`set_model`, `set_max_thinking_tokens` and `set_proactivity_level` change the Session's Model, thinking budget and proactivity level, and `list_models` lists the Models it may select. Demo path: write `list_models`, then `set_model` with one of the listed IDs, then a user record, and read the `model` of the next Provider request.

## Why

Nothing records these requests, and Ryuzi answers none of them. `set_proactivity_level` was held by the deferred row R55, but the reference answers it in any stream-json run whose `initialize` carries `proactivity` `true` (`chunk-jweyq8hm.js`, `chunk-hmb9b88s.js`, `vBl`), and f12-background-and-delegated-work/35 leaves the change of a level during a Session to this family. The spec gives the request, its reply and its correlation to this row and leaves the effect on the request to the family that owns Model and thinking. Spec: f11-peer-and-control-protocols R45.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines and the single writer of `control_response`, one reply per request and correlated by `request_id` (from 02).
- The levels of `--proactivity`, the mode each starts in and the text each adds (existing, f12/R75).
- The Session's Active Model, the Model resolver that print and the shell share, and the Providers' Model catalogs with the `availableModels` setting (existing).
Produces:
- The Session's thinking budget, a whole number or none, which `set_max_thinking_tokens` sets and clears. The `thinking` member of a Messages request reads it once f04-provider-access-and-models/22 builds that member.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the four requests is recorded as the fixture tests/fixtures/protocols/stream-json-control-model.json, through the comparator probe harness of `stock/TASK-HEADER.md`: a scripted stream-json client on piped stdin and stdout, the scripted mock Provider on loopback (`tools/mock-provider/README.md`), no sign-in and nothing read from the user's home. The cases are `list_models`; `set_model` with a Model ID, with `null`, with `default`, with no `model` member and with an ID the catalog does not list, each followed by a user record, observing the `model` of the Provider request; `set_max_thinking_tokens` with a number, with `null` and with no `max_thinking_tokens` member, each followed by a user record, observing the `thinking` member of the request, and with `thinking_display` beside it, observing the stream records; `set_proactivity_level` with each level of `--proactivity`, with an unknown one and with `offer_bypass` that is no boolean, in a run whose `initialize` carries `proactivity` `true`, in one without it, and with `CLAUDE_CODE_DISABLE_PROACTIVITY` set, each followed by a user record, observing the system prompt and the permission mode. The raw capture stays outside the repository; the fixture names its evidence ID and lists in `coverage` what it does not cover. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `list_models`, then the reply is a `success` with `request_id` of the request and a `models` list, and each entry has the keys of the recording in its order: `value`, `resolvedModel`, `displayName`, `description`, `supportsEffort`, `supportedEffortLevels`, `supportsAdaptiveThinking`, `supportsAutoMode` and `supportsThinkingOff`. The entries are the Models that Providers' catalogs or the user's configuration offer to the Session, with `value` and `resolvedModel` the Model ID unchanged, because Ryuzi has no built-in alias or Model list (ADR 0001, ADR 0003) and shows an ID unchanged (ADR 0018). A value that no catalog gives is the type's zero value (ADR 0020, ADR 0037): `supportsAutoMode` is false, and `supportsFastMode` is left out, as the reference leaves it out of a Model without fast mode. Verify: a test at AS1 compares the keys and their order to the fixture and the values to the catalog of the test's Provider.
- [ ] AC3 Given `set_model` with a Model ID, then the reply is as recorded and the next Provider request carries that Model, resolved as `--model` resolves it (ADR 0036). Given `null`, `default` or no `model` member, then the Session goes back to its default Model. Given an ID that no catalog lists, then the result is as recorded under the rules of ADR 0001 and ADR 0036. Verify: a test at AS1 compares the fixture and reads the request bodies.
- [ ] AC4 Given `set_max_thinking_tokens` with a number, `null` or no `max_thinking_tokens` member, then the reply is as recorded, a number sets the Session's thinking budget, `null` clears the override and an omitted member leaves the budget as it is. Verify: a test of the Session's thinking budget at the engine, and a test at AS1 that compares the replies to the fixture.
- [ ] AC5 The ledger row of R45 in `ledger.md` names the new tests as proof, and its gap is empty or names only the `thinking` member of the Messages request, when f04-provider-access-and-models/22 is not done; the row is `delivered` in the first case. `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC6 Given `set_proactivity_level` in a run whose `initialize` carried `proactivity` `true`, then the reply is a `success` with `level` and `permissionMode`, and the next request and the next tool call follow the new level as a launch with `--proactivity` does (f12/R75). Given an unknown level, then the reply is the error `Cannot set proactivity: unrecognized level <level> (expected one of <levels>)`, and without `proactivity` at `initialize` it is the recorded refusal. No level sets a mode that `set_permission_mode` refuses. Verify: a test at AS1 compares the fixture.
- [ ] AC7 Given `thinking_display`, then the thinking of the next replies is shown or left out in the stream records as recorded. Verify: a test at AS1 compares the fixture.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the request bodies.

## Scope

Owns: control/model.
Touches shared: none.
Out of scope: how a Model is chosen and what thinking does on the wire (F04, F05), what a level tells the Model (F12), `offer_bypass` beyond its check, and the internal members of `set_model` (`system_prompt`, `only_if_model_is_current`), which are not recorded.

## Open questions

None.
