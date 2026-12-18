---
id: f12-background-and-delegated-work/02
type: story
title: "A background sub-agent launches, notifies and respects the limits"
status: ready-for-agent
blocked_by: [01]
covers: [R3, R6, R23]
areas: [agent-background]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: A background sub-agent launches, notifies and respects the limits

## Outcome

A sub-agent can launch a nested sub-agent up to a spawn depth limit. At most a set number of sub-agents are launched and unfinished at once. A background sub-agent that stalls is ended. The launch of a background sub-agent and its notification Turn (R3) already work, and this ticket keeps them. Demo path: replay `tests/fixtures/background/nested-agents-120x40.json` in the shell and read the inner launch, then set `RYUZI_MAX_CONCURRENT_SUBAGENTS` to 2, script three Agent calls in one reply in print mode and read the third result.

## Why

The open work of R6 and R23. R3 was delivered before this ticket and is kept as a guard. Spec: f12-background-and-delegated-work R3, R6, R23.

## Interfaces

Consumes (exists at this ticket's base):
- The background launch of an Agent call in print mode and in the shell, its launch text and its notification Turn (existing; the tests of ledger row R3 name them).
- `ledger rows R1 of the family are delivered` (from 01)
Produces (exact, because later tickets and the ledger build on it):
- `RYUZI_MAX_SUBAGENT_SPAWN_DEPTH`, `RYUZI_MAX_CONCURRENT_SUBAGENTS` and `RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS` are read from the environment (the reference's `CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH`, `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS` and `CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS`, renamed by ADR 0004)
- `ledger rows R3, R6, R23 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given the script of `nested-agents-120x40.json` replayed in the shell, then the outer sub-agent's request offers `Agent` among the tools of `expected.requests.subagentTools`, the outer sub-agent's call with `run_in_background` `false` is answered with the launch text that starts `Async agent launched successfully.`, the inner sub-agent runs, and the outer sub-agent's next request carries the inner completion notification with the inner call id (`toolu_ag_nest_sub1`). The eight requests keep the order of `expected.requests.order`. Today the sub-agent is offered no `Agent` tool. Verify: an AS2 test on conhost (ADR 0001) that replays the fixture and compares the requests and the notification markers of `expected.notifications`.
- [ ] AC2 Given the same replay, then the main transcript shows `● Agent(Outer agent)`, `Backgrounded agent (↓ to manage · ctrl+o to expand)`, `● NEST_LAUNCHED`, `✻ Waiting for 1 background agent to finish` and later `● NEST_R7`, and shows no row for the inner call. The outer completion notification in the main conversation has no tool-use-id element. Verify: the same AS2 test, comparing the rows that the fixture lists.
- [ ] AC3 Given the same replay, then the metadata file of the inner sub-agent has `parentAgentId` equal to the outer sub-agent's id and `spawnDepth` 2, and the outer one has `spawnDepth` 1 and no `parentAgentId`. Verify: the same AS2 test, comparing `expected.files.metadata`.
- [ ] AC4 Given `RYUZI_MAX_SUBAGENT_SPAWN_DEPTH` set to 1, when a sub-agent calls `Agent`, then the call's result is an error that starts `Subagent nesting limit reached (depth 1 of 1).`, no nested sub-agent starts, and the print result counts the refusal under `subagent_stats.refused.depth_limit`. With the variable unset the limit is 3 (the default in `chunk-g98jnj7w.js`). The rest of the result is guidance prose: it tells the sub-agent to finish the task with its own tools and names `RYUZI_MAX_SUBAGENT_SPAWN_DEPTH` as the way to raise the limit (ADR 0025, ADR 0079). Verify: an AS3 test with the mock Provider against a new recording of the reference that this ticket adds under `tests/fixtures/background/`, taken with `CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH` set to 1 (ADR 0004: the recording sets the reference's name, Ryuzi's test sets Ryuzi's), comparing the tool result and the stream records.
- [ ] AC5 Given `RYUZI_MAX_CONCURRENT_SUBAGENTS` set to 2, when one reply carries three Agent calls, then the first two start and the third gets an error result that starts `Concurrent subagent limit reached. You can run 2 subagents at once.`, and the print result counts it under `subagent_stats.refused.concurrency_limit`. Every sub-agent that is launched and not ended counts, queued or running, because ADR 0072 runs Ryuzi's background sub-agents one after another where the reference runs them at the same time. With the variable unset the limit is 20 (`Zon` in `chunk-apeq4vjx.js`), shown by a test of Ryuzi's own with 21 calls. The rest of the result is guidance prose: do not retry, and `RYUZI_MAX_CONCURRENT_SUBAGENTS` raises the limit. Verify: an AS3 test with the mock Provider against a new recording of the reference that this ticket adds, taken with `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS` set to 2.
- [ ] AC6 Given `RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS` set to a short value and a background sub-agent whose Provider reply is held longer than that, then the sub-agent ends at the timeout and the main conversation gets the notification that the new recording shows. Verify: an AS3 test with the mock Provider against a new recording of the reference that this ticket adds, taken with `CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS` set to the same short value and the sub-agent's reply held with `b2.held`.
- [ ] AC7 The ledger rows of R3, R6 and R23 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS2 test on conhost for the nested replay (AC1 to AC3) and an AS3 test with the mock Provider for the limits and the stall (AC4 to AC6).

Guard, true before this ticket (ledger row R3 is delivered): a call without `run_in_background` `false` returns `Async agent launched successfully.` at once, a notification brings the result to a later request, and the result counts it under `started_in_background`. The existing tests of that row must keep passing.

## Edge cases to pin

- A foreground sub-agent (`run_in_background` `false`) counts toward the limit while it runs.
- A launch that is refused for the limit does not start a sub-agent and leaves no task record.

## Scope

Owns: agent-background, and the state and proof of the ledger rows of R3, R6 and R23.
Touches shared: the Agent tool's code in the engine, after 01.
Out of scope: the interactive rows (07), the progress summaries (06), and a file agent that declares `Agent` in its `tools` (ADR 0066 resolves that entry to nothing, and this ticket leaves it so). The default stall timeout without the variable is also out of scope: the reference derives it from its stream idle timeout (`Qia` in `chunk-4zpg8dzx.js`: 600000 ms with the stream watchdog off, otherwise the idle timeout plus 300000 ms), which Ryuzi does not have yet (F05's idle limits).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/subagent-run-print.json`, `tests/fixtures/background/nested-agents-120x40.json`.
- Existing tests: `apps/cli/tests/tool_loop/agent.rs`, `apps/cli/tests/print/agents.rs`, `apps/cli/src/adapters/input/tui/tests/subagent_recordings.rs`.
- The shell writes the sub-agent metadata in `apps/cli/src/adapters/input/tui/conversation/background.rs` (`spawnDepth` is fixed at 1 there today), and the print result's `subagent_stats` in `apps/cli/src/adapters/input/print.rs`.
- The reference's limits: `chunk-g998fret.js` (`So`, the refusal texts), `chunk-g98jnj7w.js` (`WL`).
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
