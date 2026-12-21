---
id: f12-background-and-delegated-work/38
type: task
title: "The engine launches background sub-agents for the shell"
status: ready-for-agent
blocked_by: []
covers: [R3, R5]
areas: [agent-launcher]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: The engine launches background sub-agents for the shell

## Outcome

Two held shell agents run together and their usage reaches the owning Session. Demo path: replay the paired launch and inspect Session totals after both finish.

## Why

Print mode and workflows need the same worker lifecycle as the shell. Spec: f12-background-and-delegated-work R3, R5.

## Interfaces

Consumes (exists at this ticket's base):
- The shell launcher, driver spending and isolated Provider requests (ADRs 0063 and 0074) (existing).
Produces (exact, because later tickets and the ledger build on it):
- `the engine launcher accepts a child request, permission channel and cancellation handle and returns the child id and a completion with usage and outcome`

## Acceptance criteria

- [ ] AC1 Move worker creation, execution and completion from the shell into the engine application layer. Each child has its own Actions and cancellation handle. It can ask the Client for permission and observe live Session policy while the main conversation runs. Verify: an engine test holds two requests across a main request, cancels one, answers the other's question and checks one terminal outcome per child without blocking the parent.
- [ ] AC2 The shell uses this launcher and keeps its views, metadata, grouped row, interruption and notification order. Verify: run the existing AS2 replays before and after, including the paired launch and permission prompt. Check that terminal rendering stays in the Client.
- [ ] AC3 First measure two workers with distinct known usage and a main request. Check the Session's spending and statistics against their sum after completion in both orders. If either omits or double counts usage, correct only that path. If both pass, report the result and drop the fix. Verify: compare the budget balance and statistics before and after each completion, including a cancelled child with usage already reported.

## Test seam

No new recording. Guard with `apps/cli/src/adapters/input/tui/tests/subagent_recordings.rs` including `subagents_parallel_run_1` and `subagent_bash_prompt`. Use a loopback Provider with controlled replies at AS3.

## Scope

Owns: agent-launcher.
Touches shared: driver Session spending, isolated requests and the shell worker handoff.
Out of scope: print scheduling (39), nesting (02) and new hook events (F10).

## Hints (may be stale)

Start at `conversation/background.rs::launch_agents` in the shell and `application/tools/agent.rs` in the engine (`next_agent`, `run_agent`, `finish_agent`). Compare the driver's charge path with the shell's direct isolated request.

## Open questions

None.
