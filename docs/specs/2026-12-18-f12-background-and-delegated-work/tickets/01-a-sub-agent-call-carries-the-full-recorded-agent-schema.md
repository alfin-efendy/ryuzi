---
id: f12-background-and-delegated-work/01
type: story
title: "A sub-agent call carries the full recorded Agent schema"
status: ready-for-agent
blocked_by: []
covers: [R1]
areas: [agent-tool-schema]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 01: A sub-agent call carries the full recorded Agent schema

## Outcome

Print mode offers the Agent tool with all seven input properties that the reference's print offer records, and it accepts a call that carries any of them. Ryuzi also follows a new recording of what the reference does with the four properties of R1 that the offer does not list (`name`, `team_name`, `mode` and `cwd`). Demo path: run a print-mode Turn on the mock Provider and read the Agent tool in the first request, then script an Agent call that carries `model`, `effort` and `isolation` and read its result.

## Why

The open work of R1. Spec: f12-background-and-delegated-work R1.

## Interfaces

Consumes (exists at this ticket's base):
- The print-mode Agent tool with the input properties `description`, `prompt`, `subagent_type` and `run_in_background` (existing).
- The recording `tests/fixtures/background/subagent-offer-print.json` (existing).
Produces (exact, because later tickets and the ledger build on it):
- `Agent` input properties in the order `description`, `prompt`, `subagent_type`, `model`, `effort`, `run_in_background`, `isolation`, with `description` and `prompt` required
- `ledger rows R1 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given a print-mode run on the mock Provider, then the Agent tool of request 1 has the input properties `description` (string), `prompt` (string), `subagent_type` (string), `model` (string, enum `sonnet`, `opus`, `haiku`, `fable`), `effort` (string, enum `low`, `medium`, `high`, `xhigh`, `max`), `run_in_background` (boolean) and `isolation` (string, enum `worktree`, `remote`), in this order. `description` and `prompt` are required, and `additionalProperties` is `false`. Today the tool offers four of the seven. Verify: an AS3 test with the mock Provider that compares request 1 with `expected.toolDefinitions.Agent.input_schema` of `tests/fixtures/background/subagent-offer-print.json`.
- [ ] AC2 Given a scripted Agent call that carries `model` `opus`, `effort` `high` and `isolation` `worktree` besides `description` and `prompt`, then the call is accepted as valid input and its result starts with `Async agent launched successfully.`, not a `tool_use_error`. Today the call is refused as invalid input. Verify: an AS3 test with the mock Provider that compares the tool result and the stream records.
- [ ] AC3 Given the new recording of the reference that this ticket adds, with one scripted Agent call each for `name`, `team_name`, `mode`, `cwd` (an absolute path of the run's workspace) and `isolation` `remote` (the harness has no remote service, so the recording shows the refusal), then Ryuzi's tool result and its sub-agent request for each case equal the recording. A `cwd` case compares the working directory that the sub-agent's request names. Identity spans are substituted by ADR 0003. Long guidance prose in a result is compared by the facts it carries (ADR 0025, ADR 0079). Verify: an AS3 test with the mock Provider against `tests/fixtures/background/` plus the new recording this ticket adds.
- [ ] AC4 The ledger row of R1 names its new proof, states for each of `name`, `team_name`, `mode` and `cwd` what the recording shows, and carries the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

Guard, true before this ticket: the Agent description names `general-purpose` and `run_in_background`, which are the markers the recording lists. The prose of the description and of each property is Ryuzi's own wording (ADR 0025, ADR 0079), so no test compares its words or its length. The `fork` marker of the recording belongs to 03, because the description must not mention a type that does not exist yet.

## Edge cases to pin

- The reference's offer lists no `name`, `team_name`, `mode` or `cwd` (the recorded offer has seven properties, and the reference's source adds `cwd` only to the schema of an internal spawn). AC3 records what a call that carries them does, so that the offer and the validation agree.

## Scope

Owns: agent-tool-schema, and the state and proof of the ledger row of R1.
Touches shared: the Agent tool's code in the engine, in sequence with 02, 03, 04 and 26, which all wait for this ticket.
Out of scope: the effect of `model` and `effort` (04), the effect of `isolation` `worktree` (26), running the sub-agent in the cloud for `isolation` `remote` (the server and web-app phase, spec R61 note), and the `fork` marker (03).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/subagent-offer-print.json`.
- The schema and the validation of the print-mode Agent tool are in `crates/ryuzi-engine/src/application/tools/agent.rs` (`SPEC`, `valid`). The shell's schema (`SHELL`) already lists `model`, `effort` and `isolation`.
- Existing tests of the offer: `apps/cli/tests/tool_loop/agent.rs::offer`.
- The reference's schema: `chunk-g998fret.js`, the definitions `ln`, `Mo` and `vr`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
