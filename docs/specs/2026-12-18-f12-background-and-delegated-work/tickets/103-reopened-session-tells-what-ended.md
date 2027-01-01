---
id: f12-background-and-delegated-work/103
type: story
title: "A reopened Session tells once what the last one left unfinished"
status: ready-for-agent
blocked_by: []
covers: [R8, R31, R36, R74, R85]
areas: [background/left-behind]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 103: A reopened Session tells once what the last one left unfinished

## Outcome

When a Session is opened again, its person and its Model learn once which background work ended with the last process and which the person had stopped. Demo path: start a background command, leave with `Exit and stop tasks`, run `ryuzi --continue` and read the row above the composer.

## Why

Three recordings show rows that Ryuzi does not draw, and another case is new in the changelog. Spec: f12-background-and-delegated-work R8, R31, R36, R74, R85.

- `● Background shell command didn't finish before the previous session ended` after a Session that was left with a command at work (`tests/fixtures/background/exit-leave-running-120x40.json`), and the same with `Background agent "…"` (`tests/fixtures/background/subagent-row-ends-120x40.json`).
- `∷ Stopped scheduled task: /loop check the build` (`tests/fixtures/background/loop-lifetime-120x40.json`, resume-pending).
- 2.1.348: "Fixed Claude restarting a background command, agent, monitor or MCP call that you had stopped, after the app restarts or you reopen the session". The strings of 2.1.358 hold "The user stopped these background tasks before the restart:" and "Background shell command was stopped by the user or by the app connected to this session". Ryuzi saves no stop of this kind in the transcript (R36), so the Model can start the work again.

A background Session already hears this of the shell that handed it over (`crates/ryuzi-engine/src/application/tools/left_behind.rs`), and a reopened Session tells it of a workflow run (`crates/ryuzi-engine/src/application/tools/workflow/unfinished.rs`).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the person stops a background command, a sub-agent, a Monitor and a moved tool server call with `x`, leaves, and opens the Session with `--resume`, `--continue` and `-p --resume`, then the rows and the next request are recorded, and with them a second reopen. Verify: the new fixture tests/fixtures/background/reopen-after-stops-120x40.json exists and names 2.1.358.
- [ ] AC2 Given a Session whose process ended with a background command, a sub-agent, a Monitor or a moved call at work, when it is opened again, then it draws the recorded row for each and the Model is told of each with the next prompt, in Ryuzi's words around the recorded summary. No Turn starts by itself. Verify: a test per kind compares the two recordings above and the new one.
- [ ] AC3 Given work that the person had stopped, when the Session is opened again, then the next request says that the person stopped it and that it is not started again unless the person asks. Verify: a test compares the fixture's facts.
- [ ] AC4 Given a scheduled job or a wake-up that `Exit and stop tasks` ended, then the reopened shell draws `∷ Stopped scheduled task: <prompt>`. A durable job draws nothing, because its file keeps it. Verify: a test compares resume-pending.
- [ ] AC5 Given a workflow run beside other unfinished work, then its row and notice stay as they are, and the rows stand in the recorded order. Verify: a test with a run, a command and a sub-agent.
- [ ] AC6 Given a moved call whose server keeps its Task (protocol 2026-07-28), when the Session is resumed within the life of that Task, then the Task is asked for again and its answer is told. Otherwise the call is told as unfinished. Verify: a test with a controlled peer that keeps one Task and forgets another.
- [ ] AC7 Given a Session that has told this once, when it is opened a second time, then no row is added and no request repeats it. Verify: a test opens the Session twice.
- [ ] AC8 The ledger rows of R8, R31, R36, R74 and R85 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out.

## Edge cases to pin

- A process that was killed and wrote no end.
- A secret in a command's description is masked as everywhere (ADR 0054).
- A Session that was compacted after the work began.

## Scope

Owns: background/left-behind.
Touches shared: the Session journal (F06) and the rows of the transcript.
Out of scope: work that goes along to a background Session (117, 118); continuing the interrupted Turn itself (f06-sessions-and-history/17).

## Open questions

None.
