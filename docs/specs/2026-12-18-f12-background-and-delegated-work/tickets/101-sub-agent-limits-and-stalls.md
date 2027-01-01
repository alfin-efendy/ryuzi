---
id: f12-background-and-delegated-work/101
type: story
title: "Up to 64 sub-agents run at once, and a stalled one ends by itself"
status: ready-for-agent
blocked_by: []
covers: [R1, R23, R66]
areas: [subagents/limits]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 101: Up to 64 sub-agents run at once, and a stalled one ends by itself

## Outcome

A Session runs up to 64 sub-agents at once, or 32 on a computer with 4 GB of memory or less. The Model is told to launch a refused one again once another has ended, and a sub-agent whose request hangs ends after a while. Demo path: let a scripted reply launch three sub-agents with `RYUZI_MAX_CONCURRENT_SUBAGENTS=2` and read the third call's result.

## Why

R23 was built to 2.1.337. The changelog changes it. Spec: f12-background-and-delegated-work R1, R23, R66.

- 2.1.349: "Changed the default limit on subagents running at once in a session from 20 to 64, or 32 with 4 GB of memory or less". Ryuzi's default is 20 (`Limits::default` in `crates/ryuzi-engine/src/application/tools/agent/nesting.rs`).
- 2.1.354: the Model no longer stops partway when it is asked for more sub-agents than can run, and no longer launches the next ones right after the person stopped all. The refusal in the strings of 2.1.358 says: "so this one has not started. Launch it again once one you started has finished, without asking the user first", and "If the user stops all of yours, ask before you go on". Ryuzi's refusal tells the Model to do the work itself.
- 2.1.339: the Model is "less likely to pick a costlier model than your session's without being asked". The strings of 2.1.358 say of the member `model`: "Name a costlier model than your own only when the user, or instructions such as CLAUDE.md or a skill, ask for that model."
- 2.1.345: "Windows: Fixed subagents and workflows failing when your computer wakes from sleep". A Windows clock runs on during sleep, so a stall limit counts it.
- Without `RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS` Ryuzi ends no stalled sub-agent and no stalled workflow agent. The reference takes its stream idle limit, at least 300 s, and adds 300 s (chunk-4zpg8dzx.js, `Qia`).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run in print mode under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a scripted reply launches one sub-agent more than `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS` allows, when it launches 65 held ones without the variable, and when the offer is read, then the refused results, the counts of the result record and the Agent tool's description and schema are recorded. Verify: the new fixture tests/fixtures/background/subagent-limits-358-print.json exists, names 2.1.358, and `make docs-check` accepts it.
- [ ] AC2 Given no variable, then 64 sub-agents run at once and the 65th launch is refused. Given 4 GB of physical memory or less, then 32 run. Given the variable, then its value counts, as today. Queued, foreground and nested launches count. Verify: engine tests with a given memory size, and the recorded 65 launches at the executable seam.
- [ ] AC3 Given a refused launch, then its result opens with the recorded first sentence, and Ryuzi's own words after it say that this sub-agent has not started, that the Model launches it again once one has ended and without asking, that it does not try again or poll before that, that it asks the person first when the person stopped them all, and that the person can raise the limit with the variable (ADR 0025). Verify: a test reads each fact, and the counts equal the fixture.
- [ ] AC4 Given the offer of the Agent tool in both Clients, then the description of `model` says that a costlier Model than the conversation's own is named only when the person, an instruction file or a skill asks for it. Verify: a test of the offered schema.
- [ ] AC5 Given no stall variable, when the request of a background sub-agent or of a workflow's agent makes no progress for the default time of 600 s, then it ends as a stall does today: the sub-agent with the recorded reason, the workflow's agent with a retry. Verify: tests on a controlled clock, with the variable unset and set.
- [ ] AC6 Given a computer that sleeps for longer than the stall time while a sub-agent's request is out, when it wakes, then the sleep does not count: the request goes on, or is sent again by the rules for a lost connection, and the sub-agent does not fail as stalled. Verify: a test on a controlled clock in which the time between two looks jumps by an hour.
- [ ] AC7 The ledger rows of R1, R23 and R66 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS1 and AS3 of the root spec: the executable in print mode with a fresh profile, its stream and the requests to the mock Provider. The clock and the memory size are given to the engine in its tests.

## Edge cases to pin

- The limit is reached by sub-agents that only wait for a permission.
- A memory size that the system does not tell: 64.
- f05-turns-and-streaming/10 reads the variable of the stream idle limit. Whichever ticket lands second takes the default stall time from it.

## Scope

Owns: subagents/limits.
Touches shared: the launch check in `crates/ryuzi-engine/src/application/tools/agent/nesting.rs` and the watchdog in `crates/ryuzi-engine/src/application/driver/launcher.rs`.
Out of scope: the limit of a workflow run, which has a formula of its own (D16); the idle limit of the main conversation's stream and its variable (f05-turns-and-streaming/10); ultracode, which lifts the limit in the shell (130).

## Hints (may be stale)

The recording with 65 launches needs 65 held replies of the mock. When the harness cannot hold that many, the fixture says so, and the default rests on the changelog.

## Open questions

None.
