---
id: mods/12
type: story
title: "Mods hear sub-agents and a workflow's agents"
status: ready-for-agent
blocked_by: [10, 11]
covers: [R1, R17, R18]
areas: [mods/agents]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: Mods hear sub-agents and a workflow's agents

## Outcome

A mod hears when a sub-agent or a workflow's agent is about to start, what it calls and when it ends, and may choose its Model or refuse it. Demo path: run a mod that logs `agent.spawn` and `tool.call`, ask for a sub-agent, and read its `agentId` in the log of its calls.

## Why

The live map of `claude-security` shows which agent reads which file, and its agents run in a workflow. Spec: mods R18, R17 (`agent.spawn`), R1 (sub-agents use the mods of their Session).

## Interfaces

Consumes (exists at this ticket's base):
- the event `tool.call` around the whole of a call: the PreToolUse commands, the permission rules and the question, the tool, the PostToolUse commands (from 10)
- the events `turn.start` and `turn.complete` of the main conversation, with one `turnId` for both (from 11)
- The launcher of sub-agents and the agents of a workflow run (existing).
Produces (exact, because 43 and 44 build on it):
- the event `agent.spawn`, and `agentId` on `tool.call`, `turn.start` and `turn.complete` of an agent

## Acceptance criteria

- [ ] AC1 Given a sub-agent that the Model starts, then `agent.spawn` arrives before its first request with the fields of the contract that apply, and its `tool.call`, `turn.start` and `turn.complete` carry one `agentId`. Verify: a test at AS3 with a sub-agent that calls one tool.
- [ ] AC2 Given a workflow with two agents, then each raises `agent.spawn` with `workflow.runId`, which is the id in the Workflow tool's result, and with its own `workflow.agentIndex`. Verify: a test at AS3.
- [ ] AC3 Given a hook that answers another `model`, then the agent's requests go to that Model. Given `{ deny: 'too many' }`, then the agent does not start and the Model reads the reason as the tool's error. Verify: a test at AS3 for both, and for a workflow's agent.
- [ ] AC4 Given a hook of `turn.start` with an `agentId` that does not end, then the agent's first request leaves after 3 seconds. Verify: a test with a shorter bound.
- [ ] AC5 Given a sub-agent of a sub-agent, a background one, and one that is resumed, then `parentAgentId`, `background` and `resume.agentId` say so. Verify: a test at AS5 for each.
- [ ] AC6 Given a deny rule and a mod that changes a sub-agent's input, then the rule checks the changed input. Verify: a test at AS3.

## Test seam

AS3 of the root spec for the requests of the agents, and AS5 for the events.

## Edge cases to pin

- A Model that the mod names and that does not exist fails as one that the Model named does.
- A teammate in the same process has `isTeammate: true`.
- Many agents at once: no agent waits for the hook of another.

## Scope

Owns: mods/agents.
Touches shared: the launcher of sub-agents and the agents of a workflow.
Out of scope: `agent.offer` and `agent.report`, which are missing parts.

## Hints (may be stale)

- `crates/ryuzi-engine/src/application/driver/launcher.rs` runs a sub-agent's hooks, `application/tools/agent.rs` starts it, and `application/tools/workflow/agents.rs` starts those of a workflow.

## Open questions

None.
