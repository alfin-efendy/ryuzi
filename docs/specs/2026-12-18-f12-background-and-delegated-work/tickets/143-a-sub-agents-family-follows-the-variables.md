---
id: f12-background-and-delegated-work/143
type: story
title: "A sub-agent's Model family follows the default-Model variables and tells where it stepped down"
status: draft
blocked_by: []
covers: [R12]
areas: [subagents/family-model]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 143: A sub-agent's Model family follows the default-Model variables and tells where it stepped down

## Outcome

A sub-agent that is named by a family (`opus`, `sonnet`, `haiku`, `fable`) runs on the Model that the person's variable gives that family, and its records name the Model that answered. Demo path: set `ANTHROPIC_DEFAULT_OPUS_MODEL`, let the Model start an agent with `model: opus`, and read the `model` of the sub-agent's request.

## Why

The reference maps a family through `ANTHROPIC_DEFAULT_OPUS_MODEL` and the variables like it, for a sub-agent too. Ryuzi reads none of them, and takes the newest Model of ADR 0099. f04-provider-access-and-models/15 reads the variables and proves them for `--model` and `/model`, and f04-provider-access-and-models/19 lets a family step down to an older Model (2.1.352, ADR 0105). Neither covers a sub-agent's family under the variables, nor what the sub-agent's records tell after a step. Spec: f12-background-and-delegated-work R12.

## Interfaces

Consumes (exists at this ticket's base):
- The reading of the default-Model variables (f04-provider-access-and-models/15) and the list of older Models of a family with its step (f04-provider-access-and-models/19), both of another spec.
- The choice of a sub-agent's Model and its metadata (existing, ADR 0096, ADR 0099).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run in print mode under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with `ANTHROPIC_DEFAULT_OPUS_MODEL` and `ANTHROPIC_DEFAULT_HAIKU_MODEL` set to IDs that the mock answers, when a family is named by an Agent call, by an agent file, by `CLAUDE_CODE_SUBAGENT_MODEL`, by a workflow's `agent()`, and by a call whose family is that of the main Model, and when the mock refuses the newest Opus with 404 `not_found_error` for a sub-agent without such a variable, then each request, the launch result, the sub-agent's metadata file and `modelUsage` are recorded. Verify: the new fixture tests/fixtures/background/subagent-family-variables-print.json exists and names 2.1.358.
- [ ] AC2 Given each way to name a family, then the sub-agent's request names the recorded Model. On a Provider other than Anthropic the variables change nothing (ADR 0042). Verify: a test per way compares the fixture, and one runs on an OpenAI Provider.
- [ ] AC3 Given a family that stepped down, then the launch result, the metadata and the sub-agent's detail in `/tasks` name the Model that answered, and a resume of the sub-agent goes on with it. Verify: a test in both Clients.
- [ ] AC4 The ledger row of R12 names the new fixture and tests as proof, and its gap loses the variables and the step. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS3 of the root spec: print runs against the mock Provider, seen through the requests and the files of the Session. AC3 is also seen in the shell.

## Edge cases to pin

- `RYUZI_SUBAGENT_MODEL_FORCE` with a family: the variable of the family still holds.
- A variable that names a Model which the settings block: the sub-agent's call is answered as for any blocked Model.

## Scope

Owns: subagents/family-model.
Touches shared: the choice of a sub-agent's Model.
Out of scope: reading the variables and the rows of `/model` (f04-provider-access-and-models/15), the list and the step itself (f04-provider-access-and-models/19), and the main conversation that runs as an agent (135).

## Open questions

- Waits for f04-provider-access-and-models/15 and f04-provider-access-and-models/19, tickets of another spec, which read the variables and build the step.
