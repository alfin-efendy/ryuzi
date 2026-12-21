# 0072. Run a background sub-agent after its launching Turn has ended

- Status: superseded by 0088
- Date: 2026-12-17
- Decided by: not recorded
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: a background sub-agent is queued and runs after its launching Turn, where the comparator runs it beside the main conversation
- Spec: none
- Amends: 0066
- Amended by: none
- Superseded by: 0088

## Context

None recorded.

## Decision

In print mode an Agent call without `run_in_background: false` (true or the member left out) launches the sub-agent in the background: the call answers at once with the launch text (`agent::launch_text`) and the launch record, and the sub-agent is queued. Ryuzi runs the queued sub-agents one after another, in launch order, once the launching Turn's last reply is recorded, and tells each one's end in a notification that is the prompt of a Turn of its own (`agent::run_launched`, `Actions::awaits_agent_turn`). A call with `run_in_background: false` waits for the sub-agent and hands its final answer back in the call's result. The comparator runs a background sub-agent at the same time as the main conversation; Ryuzi keeps one conversation at a time, which keeps the recorded texts, the request order and the record order with no shared state between running conversations.

A call without the member launches in the background as the recording `subagent-run-print` shows: run 1 omits `run_in_background` and run 2 sends false. The prose the Model is sent is Ryuzi's own under ADR 0025: the launch text, the notification's `NOTICE` and note `NOTE`, and the Agent tool's description and `run_in_background` description (`SPEC` in `crates/ryuzi-engine/src/application/tools/agent.rs`). A background sub-agent is narrowed by its agent file exactly as a foreground one (ADR 0066), with the permission state its parent had at the launch; this replaces ADR 0066's sentence that a call with `run_in_background` true is refused.

## Options not chosen

Real concurrency would need a second Turn loop on another thread, with the Actions, permission judgement, hooks and spending shared across threads, and is left to later work.

## Consequences

What follows from this order is recorded as different: no notification can reach the launching Turn; a held result includes the queued sub-agents' run in its `duration_ms`, where the comparator's is the Turn's own time; and the Stop hooks of the launching Turn run after the queued sub-agents have run (the order in `apps/cli/src/adapters/input/print.rs` and `crates/ryuzi-engine/src/application/tools/turn_loop.rs`, not measured against the comparator). The order is the launching reply recorded, then the queued sub-agents run, then the launching Turn's Stop hooks and any further request a block asks for, then the notification Turns. With stream-json input, a launched sub-agent's notification Turn runs right after its launching Turn and before the Turn of queued user records (not measured against the comparator).

## Evidence

Evidence: fixtures `background/subagent-run-print.json`, `background/subagent-custom-print.json`, `background/subagent-offer-print.json`, `background/subagent-tools-print.json` and `extensions/plugin-dir-agents-hooks-mcp-print.json`; the measurement cases `bg-true`, `bg-fail`, `bg-denied`, `bg-escape` and `bg-early-end`; offline tests in `apps/cli/tests/print/agents.rs`, `apps/cli/tests/tool_loop/agent.rs`, `crates/ryuzi-engine/src/application/tools.rs` and `crates/ryuzi-engine/src/application/tools/agent.rs`. Not measured: the points in the compatibility register.
