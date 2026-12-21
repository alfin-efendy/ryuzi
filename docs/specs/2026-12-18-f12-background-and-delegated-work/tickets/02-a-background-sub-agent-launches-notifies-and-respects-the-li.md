---
id: f12-background-and-delegated-work/02
type: story
title: "A background sub-agent launches, notifies and respects the limits"
status: ready-for-agent
blocked_by: [01, 39]
covers: [R3, R6, R23]
areas: [agent-background]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: A background sub-agent launches, notifies and respects the limits

## Outcome

A sub-agent can launch a nested sub-agent up to a spawn depth limit. At most a set number of sub-agents are launched and unfinished at once. A background sub-agent that stalls is ended. The launch of a background sub-agent and its notification (R3) already work, and this ticket keeps them. Demo path: replay `tests/fixtures/background/nested-agents-120x40.json` in the shell and read the inner launch, then set `RYUZI_MAX_CONCURRENT_SUBAGENTS` to 2, script three Agent calls in one reply in print mode and read the third result.

## Why

The open work of R6 and R23. R3 was delivered before this ticket and is kept as a guard. Spec: f12-background-and-delegated-work R3, R6, R23.

## Interfaces

Consumes (exists at this ticket's base):
- `print mode runs background agents during the launching Turn and delivers each completion once` (from 39)
- `ledger rows R1 of the family are delivered` (from 01)
Produces (exact, because later tickets and the ledger build on it):
- `RYUZI_MAX_SUBAGENT_SPAWN_DEPTH`, `RYUZI_MAX_CONCURRENT_SUBAGENTS` and `RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS` are read from the environment (the reference's `CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH`, `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS` and `CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS`, renamed by ADR 0004)
- `nested launches with parent metadata, depth and concurrency checks and explicit stall timeout`
- The historical 07 interface `ledger rows R3, R6, R23 of the family are delivered` describes its guard only. AC7 governs proof.

## Acceptance criteria

- [ ] AC1 Given the script of `nested-agents-120x40.json` replayed in the shell, then the outer sub-agent's request offers `Agent` among the tools of `expected.requests.subagentTools`, the outer sub-agent's call with `run_in_background` `false` is answered with the launch text that starts `Async agent launched successfully.`, the inner sub-agent runs, and the outer sub-agent's next request carries the inner completion notification with the inner call id (`toolu_ag_nest_sub1`). In the controlled replay the eight requests keep the order of `expected.requests.order`. Enable Agent in the child judgement and dispatch the nested call through the shared launcher. Derive parent id and depth at each launch. Keep file-agent exclusions. Verify: an AS2 test on conhost (ADR 0001) that replays the fixture and compares the requests and the notification markers of `expected.notifications`.
- [ ] AC2 Given the same replay, then the main transcript shows `● Agent(Outer agent)`, `Backgrounded agent (↓ to manage · ctrl+o to expand)`, `● NEST_LAUNCHED`, `✻ Waiting for 1 background agent to finish` and later `● NEST_R7`, and shows no row for the inner call. The outer completion notification in the main conversation has no tool-use-id element. Verify: the same AS2 test, comparing the launch and `after-nest` rows.
- [ ] AC3 Given the same replay, then the metadata file of the inner sub-agent has `parentAgentId` equal to the outer sub-agent's id and `spawnDepth` 2, and the outer one has `spawnDepth` 1 and no `parentAgentId`. Verify: the same AS2 test, comparing `expected.files.metadata`.
- [ ] AC4 Given `RYUZI_MAX_SUBAGENT_SPAWN_DEPTH` set to 1, when a sub-agent calls `Agent`, then the call's result is an error that starts `Subagent nesting limit reached (depth 1 of 1).`, no nested sub-agent starts, and the print result matches the recording for `subagent_stats.refused.depth_limit`. With the variable unset the limit is 3 (the default in `chunk-g98jnj7w.js`). The rest of the result is guidance prose: it tells the sub-agent to finish the task with its own tools and names `RYUZI_MAX_SUBAGENT_SPAWN_DEPTH` as the way to raise the limit (ADR 0025, ADR 0079). Verify: an AS3 test with the mock Provider against a new recording of the reference that this ticket adds under `tests/fixtures/background/`, taken with `CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH` set to 1 (ADR 0004: the recording sets the reference's name, Ryuzi's test sets Ryuzi's), comparing the tool result and the stream records.
- [ ] AC5 Given `RYUZI_MAX_CONCURRENT_SUBAGENTS` set to 2, when one reply carries three Agent calls, then the first two start and the third gets an error result that starts `Concurrent subagent limit reached. You can run 2 subagents at once.`, and the print result matches the recording for `subagent_stats.refused.concurrency_limit`. Hold both replies through the third call. Check the prefix and counter against `chunk-g998fret.js` (the `concurrency_limit` branch) and the stream recording. With the variable unset the limit is 20 (`Zon` in `chunk-apeq4vjx.js`), shown by a test of Ryuzi's own with 21 calls. The rest of the result is guidance prose: do not retry, and `RYUZI_MAX_CONCURRENT_SUBAGENTS` raises the limit. Verify: an AS3 test with the mock Provider against a new recording of the reference that this ticket adds, taken with `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS` set to 2.
- [ ] AC6 Given `RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS` set to a short value and a background sub-agent whose Provider reply is held longer than that, then the sub-agent ends at the timeout and the main conversation gets the notification that the new recording shows. Verify: an AS3 test with the mock Provider against a new recording of the reference that this ticket adds, taken with `CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS` set to the same short value and the sub-agent's reply held with `b2.held`.
- [ ] AC7 Keep R3 as an existing guard, including its ticket cell. Name 02 and the new tests on R6 and R23. Leave R23 `partial` for F05's idle timeout and any F01 refusal counter gap. Leave any missing F10 nested hook events in R6's gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

For AC4 and AC5, `tests/fixtures/background/subagent-offer-print.json` `expected.stdoutJson.subagent_stats.refused` shows both counters at zero. `chunk-g998fret.js` calls `recordRefused` for each reason. Record the actual increment or omission on refusal. Compare the observed result and leave missing F01 record fields in the partial R6 or R23 gap. F01 owns the shape.

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use print stream-json for AC4–AC6. Compare the launch and notification facts of AC1, including the recipient, child id, result and completion state.

The family spec's Testing decisions: an AS2 test on conhost for the nested replay (AC1 to AC3) and an AS3 test with the mock Provider for the limits and the stall (AC4 to AC6).

Guard, true before this ticket (ledger row R3 is delivered): a call without `run_in_background` `false` returns `Async agent launched successfully.` at once, a notification brings the result to a later request, and the result counts it under `started_in_background`. The existing tests of that row must keep passing.

## Edge cases to pin

- Record a foreground child attempting a nested launch under a limit of one. Compare whether the parent counts and whether a refusal produces a Task record.
- A launch that is refused for the limit does not start a sub-agent and leaves no task record.

## Scope

Owns: agent-background, and the state and proof of R6 and R23.
Touches shared: the Agent tool's code in the engine, after 01 and 39. 02, 03, 05 and 26 change Agent launch preparation in `application/tools/agent.rs`. Land one change at a time and rebase after each landing.
Out of scope: the interactive rows (07), the progress summaries (06), and a file agent that declares `Agent` in its `tools` (ADR 0066 resolves that entry to nothing, and this ticket leaves it so). The default stall timeout without the variable is also out of scope: the reference derives it from its stream idle timeout (`Qia` in `chunk-4zpg8dzx.js`: 600000 ms with the stream watchdog off, otherwise the idle timeout plus 300000 ms), which Ryuzi does not have yet (F05's idle limits).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/subagent-run-print.json`, `tests/fixtures/background/nested-agents-120x40.json`.
- Existing tests: `apps/cli/tests/tool_loop/agent.rs`, `apps/cli/tests/print/agents.rs`, `apps/cli/src/adapters/input/tui/tests/subagent_recordings.rs`.
- Follow 38's launcher from `crates/ryuzi-engine/src/application/tools/agent.rs`. Replace the child dispatch assumption there, the blanket child exclusion in `judgement.rs::disabled_for` and the fixed depth originally in the shell's `conversation/background.rs`. Update the no-nesting test in `apps/cli/tests/tool_loop/agent.rs`.
- The reference’s limits: `chunk-g998fret.js` (`So`, the refusal texts), `chunk-g98jnj7w.js` (`WL`).
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
