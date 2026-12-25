---
id: f12-background-and-delegated-work/79
type: story
title: "Apply the background switches to sub-agents in the shell"
status: ready-for-agent
blocked_by: [13, 78]
covers: [R34]
areas: [agent-background-switches]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 79: Apply the background switches to sub-agents in the shell

## Outcome

`RYUZI_DISABLE_BACKGROUND_TASKS` and `RYUZI_AUTO_BACKGROUND_TASKS` change sub-agents as they do in the reference. Demo path: start the shell with the first one set, ask for a sub-agent, and see it run in the foreground.

## Why

In the shell the first switch leaves the Agent and Bash offers as they are. The second is not read for a foreground sub-agent in either Client. Spec: f12-background-and-delegated-work R34.

## Interfaces

Consumes (exists at this ticket's base):
- The switches in print mode (from 13).
- `the shell offers fork and worktree isolation` (from 78).
Produces (exact, because later tickets and the ledger build on it):
- `both background switches apply to sub-agents in both Clients`

## Acceptance criteria

- [ ] AC1 The reference is recorded with each switch: the interactive shell's Bash and Agent offers and one sub-agent under `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS`, and a foreground sub-agent that runs past the source's delay under `CLAUDE_AUTO_BACKGROUND_TASKS` in both Clients. Verify: new recordings `agent-switches-120x40.json` and `agent-switches-print.json` in `tests/fixtures/background/`.
- [ ] AC2 With the first switch the shell's offers and the sub-agent's run are as recorded. Verify: a test in `apps/cli/src/adapters/input/tui/tests/subagent_recordings.rs`.
- [ ] AC3 With the second switch a foreground sub-agent does what AC1 recorded, and its end is told once. Verify: tests in `apps/cli/tests/print/switches.rs` and `subagent_recordings.rs`, on a controlled clock.
- [ ] AC4 The ledger row of R34 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The print Client and the shell's unit seam against the offline Provider, on a controlled clock.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: agent-background-switches.
Touches shared: the Agent launch code.
Out of scope: `RYUZI_DISABLE_BG_SHELL_PRESSURE_REAP` and `RYUZI_DISABLE_BG_EXIT_HANDOFF`; a moved MCP call (82).

## Hints (may be stale)

- The function to change most is `enable_agents_with` in `crates/ryuzi-engine/src/application/tools/agent.rs`, where the shell is left out of the switch.
- Source: chunk-jxetey4p.js reads the automatic switch for the Agent tool.

## Open questions

None.
