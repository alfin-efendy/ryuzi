---
id: f04-provider-access-and-models/19
type: story
title: "A Model family steps down to an older Model when the newest is refused"
status: ready-for-agent
blocked_by: []
covers: [R29]
areas: [selection/access-fallback]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: A Model family steps down to an older Model when the newest is refused

## Outcome

When the account or a gateway does not have the newest Model of a family, a run that named the family goes on with the next older one and says so. `RYUZI_NO_MODEL_FALLBACK` and `RYUZI_DISABLE_MODEL_ACCESS_FALLBACK` turn that off, and `RYUZI_SKIP_MODEL_ACCESS_MEMORY` turns its memory off. Demo path: let the recording endpoint answer 404 for the newest Opus, run `ryuzi -p --model opus`, and read the older Opus in the next request.

## Why

Row R29 is unmeasured: nothing records the step down, and Ryuzi has none. Spec: f04-provider-access-and-models R29 (the overload fallback is F05's). ADR 0105 decides where the older Models come from and when a run steps down.

What the changelog says of 2.1.358:

- The Default, `opus` and `sonnet` step down when a gateway at `ANTHROPIC_BASE_URL` refuses the newest Model, and `--agent` with a Model family steps down on Anthropic's own API too (2.1.352).
- A prompt hook behind such a gateway tries the older Model that the conversation went on with (2.1.354).
- No Opus and a Sonnet that `deniedModels` blocks do not fail every message (2.1.349).

What the source of 2.1.337 shows (`chunk-48dbct1s.js`, `chunk-z79m1y9t.js`): each family has an ordered list, a refused Model is remembered for ten minutes (`du=600000`), and a family that the user pinned with a default-Model variable has no step (`ix`). `CLAUDE_CODE_NO_MODEL_FALLBACK` and `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK` each turn the steps off (`Y6t`). The refusal row reads "`<id>` is not available to this account. Ask your cloud admin to enable it, or choose another model." Opus 4 and Opus 4.1 are moved to the current Opus with the row `⚠ <id> is automatically remapped to <Model> (…)`, unless `CLAUDE_CODE_DISABLE_LEGACY_MODEL_REMAP` keeps the requested Model (`TU`, `utl`). The strings of 2.1.358 hold these texts.

The steps of the cloud platforms wait with the platforms (R17).

## Interfaces

Consumes (exists at this ticket's base):
- The table of the newest Model of each family, `FAMILIES` in `crates/ryuzi-engine/src/domain/model.rs`, and the choice of a family's Model on a Provider with a catalog (existing, ADR 0099).
- The refusal of a Model by 404 `not_found_error` and 403 `permission_error` before any content (existing).
Produces (exact, because no other ticket of this family builds on it):
- The ordered list of older Models of each family, beside the table of the newest.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode with text and json and in the shell at 120x40, for a mock Provider at `ANTHROPIC_BASE_URL` that refuses the newest Opus and Sonnet with 404 `not_found_error` and with 403 `permission_error`: `--model default`, `opus` and `sonnet`; an agent file with `model: opus`, run by `--agent` and as a sub-agent; every Model of a family refused; a second prompt of the same Session; a family that `ANTHROPIC_DEFAULT_OPUS_MODEL` pins; the newest Model named by its ID; `/model opus`, whose check request is refused; each of the four variables; and `--model claude-opus-4-1`. Verify: manual: the new fixture tests/fixtures/selection/model-access-step-down.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 The list of each family stands in `crates/ryuzi-engine/src/domain/model.rs`, newest first, below its Model of ADR 0099. It holds the IDs of the recording, and then those that Anthropic's page "Models overview" names as still served on the day of the change, with that page named beside them. Verify: a unit test holds that each list starts below the newest Model, that no ID stands twice and that every ID holds the family's word.
- [ ] AC3 Given a family named by a sub-agent, a workflow's agent or the agent of `--agent`, when the Provider refuses its Model as recorded before any content, then the next request names the next Model of the list, on the same Provider and the same account, until one answers or the list ends with the refusal. A Model that the Provider's catalog does not list, or that the settings block, is passed over. Verify: a test at the recording endpoint for each way to name a family, one with a Provider that has a catalog, and one where content came first and nothing is sent again.
- [ ] AC4 Given `--model` or `/model` with an alias, then the alias goes out unchanged first (ADR 0001), and after its refusal the newest Model of the family and then the older ones. Given an ID that the user named or pinned, then no other Model is asked and the refusal is shown as today. Verify: a test at the recording endpoint compares the `model` of every request.
- [ ] AC5 Given a refusal, then the next prompt of the process goes to the Model that answered, for ten minutes. With `RYUZI_SKIP_MODEL_ACCESS_MEMORY` it starts at the newest again. With `RYUZI_NO_MODEL_FALLBACK` or `RYUZI_DISABLE_MODEL_ACCESS_FALLBACK` no step is taken. The same three names with `CLAUDE_CODE_` change nothing (ADR 0004). Verify: a test at the recording endpoint, one case for each variable, with a clock the test sets.
- [ ] AC6 Given a step, then the shell shows the recorded row with both Models, text output says nothing, and `modelUsage` names the Model that answered. Verify: a test at the terminal seam and the print-mode tests of AC3 compare the fixture.
- [ ] AC7 Given Opus 4 or Opus 4.1 named by its ID, then the request goes to the current Opus with the recorded row, and with `RYUZI_DISABLE_LEGACY_MODEL_REMAP` the ID goes out unchanged without a row. Verify: a test at the terminal and one at the executable seam.
- [ ] AC8 The ledger row of R29 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint. The rows of the shell are observed at AS2 on conhost (ADR 0001), 120x40.

## Edge cases to pin

- No step leaves the Turn's Provider (ADR 0001, ADR 0075). A family's word means nothing at OpenAI, Antigravity or OpenCode, so nothing steps down there.
- `--fallback-model` and `fallbackModel` are the user's own list and come first (ADR 0105). f05-turns-and-streaming/31 moves on in that list after such a refusal. Whichever ticket lands second holds the test that the built-in list follows it.
- `/model <alias>` sends a check request first (14). Whether the step is taken at that check or at the next prompt follows the recording.
- Two sub-agents that are refused at the same moment take the same step.
- A prompt hook and the other helper requests that name a family use the Model that the conversation went on with.

## Scope

Owns: selection/access-fallback.
Touches shared: the Model of an agent's family (f12-background-and-delegated-work R12), the two variables that f05-turns-and-streaming/23 also reads for the user's own list, and the table of Claude Models that 30 also extends.
Out of scope: `--fallback-model` and the overload fallback (F05), the steps of the cloud platforms (deferred, R17), `deniedModels` itself (49), and the warning of a Model near its end (51).

## Open questions

None.
