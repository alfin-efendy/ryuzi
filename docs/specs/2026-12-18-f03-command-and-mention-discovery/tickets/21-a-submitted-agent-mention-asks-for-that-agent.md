---
id: f03-command-and-mention-discovery/21
type: story
title: "A prompt that names an agent tells the Model so"
status: ready-for-agent
blocked_by: []
covers: [R34]
areas: [discovery/submitted-agent-mention]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: A prompt that names an agent tells the Model so

## Outcome

`@"reviewer (agent)"` or `@agent-reviewer` in a submitted prompt makes Ryuzi tell the Model that the user asked for that agent. Demo path: send `let @"probe-agent (agent)" look at it.` and read the request. Its environment message starts with the sentence that names `probe-agent`.

## Why

Ryuzi inserts the mention and then sends nothing for it (`crates/ryuzi-engine/src/domain/context.rs` only keeps it from being read as a file). `tests/fixtures/discovery/agent-and-resource-mentions-120x40.json` records the reference: the system-role message before the prompt starts with a sentence that asks the Model to invoke the agent by its name. No row of F03 or F07 names it. The changelog of 2.1.339 adds: "`@agent-name` mentions being ignored when a period follows". Spec: f03-command-and-mention-discovery R34.

Static reading, which the recording confirms or corrects (chunk-apeq4vjx.js, `_3r`, `IVi`): both spellings count, each agent once, and only for an agent type that the Session offers. 2.1.337 reads `@agent-name.` with the period as part of the name.

## Interfaces

Consumes (exists at this ticket's base):
- The agent types a Session offers and the environment message of a request (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode, when the prompt holds `@"probe-agent (agent)"`, `@agent-probe-agent`, the same before `.`, `,`, `?` and a closing bracket, both spellings of one agent, two agents, an unknown agent, a plugin's agent and `mail@agent-probe-agent`, then the messages of each request are recorded. Verify: the new fixture tests/fixtures/discovery/submitted-agent-mentions-print.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each prompt, then the request names the recorded agents at the recorded place, in Ryuzi's own words (ADR 0025, ADR 0079), and the prompt goes out as typed. Verify: a test at the executable seam compares the named agents and their place.
- [ ] AC3 Given the same prompts in the shell and in a stream-json user record, then the requests name the same agents. Verify: a test for each.
- [ ] AC4 Given a prompt that a hook, a scheduled job or another Session wrote, then the mention counts or not as recorded. Verify: a test with a scheduled prompt.
- [ ] AC5 Given the same Session on the Chat Completions and Responses adapters, then the sentence reaches the Provider too. Verify: a test with the mock of each.
- [ ] AC6 The ledger row of R34 has the state `delivered` with the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec against the mock Provider, and AS2 for the shell.

## Scope

Owns: discovery/submitted-agent-mention.
Touches shared: the environment message of F07.
Out of scope: files and resources that a prompt mentions (f07-context-and-memory/15), and a teammate's message (16).

## Open questions

None.
