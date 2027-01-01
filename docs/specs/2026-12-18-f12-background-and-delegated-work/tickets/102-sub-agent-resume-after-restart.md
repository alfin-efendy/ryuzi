---
id: f12-background-and-delegated-work/102
type: story
title: "A message resumes an ended or stopped sub-agent, also after a restart"
status: ready-for-agent
blocked_by: []
covers: [R7, R11, R19]
areas: [subagents/resume]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 102: A message resumes an ended or stopped sub-agent, also after a restart

## Outcome

A sub-agent that ended, or that Ctrl+C or TaskStop stopped, goes on when the Model sends it a message, also in a Session that was closed and resumed. Demo path: let a background sub-agent finish, leave the shell, run `ryuzi --resume <id>`, ask for more of that work and see the sub-agent go on from its history.

## Why

Ryuzi keeps what an ended sub-agent needs in memory alone (`Kept` in `crates/ryuzi-engine/src/application/tools/agent/resume.rs`), so no message reaches it after a restart. The reference reads the transcript on disk (chunk-r8434nwf.js: "disk transcript missing; using"). Ryuzi writes that transcript already, in both Clients (ADR 0096). Spec: f12-background-and-delegated-work R7, R11, R19.

The changelog also changes what was built:

- 2.1.349: "Fixed Ctrl+C at an idle prompt stopping background agents for good: Claude can now resume them when you ask, also after `claude --resume`". Ryuzi refuses every one that the person stopped (`stopped_by_person` in `crates/ryuzi-engine/src/application/tools/messaging.rs`).
- 2.1.352: a sub-agent that the Model had stopped refused to go on, because it was told that the person had rejected its command.
- 2.1.348: "No transcript found for agent ID" for an earlier sub-agent after `/branch`.
- 2.1.354: a sub-agent that is resumed after the plan's usage limit is "told that files may have changed".

The strings of 2.1.358 hold the note for one that Ctrl+C stopped: "You have now been resumed, so a line above that tells you to stop and wait no longer holds. A tool call that was running then may have run in part or in full, so check before you repeat it."

R11 owes two members of a fork's transcript: the `fork-context-ref` record and `isFork` in its metadata.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because another ticket builds on it):
- `an ended or stopped sub-agent goes on from its transcript in a later process`

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a sub-agent ended, was stopped with Ctrl+C at an idle prompt, with the stop chord, with `x` on its row and by TaskStop during a call, and the Model then sends it a message in the same Session, after an exit and `--resume`, and after `/branch`, then the answers of SendMessage, the sub-agent's next request and its end are recorded, for the shell and for `-p --resume`. Verify: the new fixtures tests/fixtures/background/agent-resume-restart-120x40.json and tests/fixtures/background/agent-resume-restart-print.json exist and name 2.1.358.
- [ ] AC2 Given a Session that is resumed in a new process, when SendMessage names an ended sub-agent of it by agent ID or by name, then that one goes on with its whole history, its type's tools, the Model and effort of its metadata and the message as its next prompt, under the recorded answer. Nothing that it ran runs again, and its calls are judged against the Session as it is now. Verify: a test per Client compares the fixtures.
- [ ] AC3 Given a sub-agent that Ctrl+C stopped, when the person asks to go on and the Model sends it a message, then it is resumed, and its next request says that the person stopped it and has it go on, that a call which ran then may have run in part, and that what it had started may have ended. One stopped with `x` or the stop chord is answered as recorded. Verify: a test per kind of stop compares the fixture.
- [ ] AC4 Given a sub-agent that TaskStop stopped while a call ran, when a message resumes it, then its history says that the call was stopped, and nowhere that the person refused it. Verify: a test reads the next request for the words of a person's refusal and finds none.
- [ ] AC5 Given a Session made with `/branch`, `/fork` or `--fork-session`, when a message names a sub-agent of the conversation it was made from, then a copy of that sub-agent's history goes on under the new Session, and the first Session's transcript file stays byte for byte as it was. Verify: a test compares the file before and after.
- [ ] AC6 Given an agent ID whose transcript is missing, damaged or of another Session, or whose history went to another Provider than the one in use, then nothing starts and no request goes out. The answer is the recorded one, and for the other Provider the question or refusal of ADR 0100. Verify: a test per case reads the requests.
- [ ] AC7 Given a background sub-agent that waited until a used-up account was free again (ADR 0101), when it goes on, then the request that goes on says that files may have changed during the wait. Verify: a test with a refused request, a controlled clock and the next request.
- [ ] AC8 Given a fork, then its transcript opens with the recorded `fork-context-ref` record and its metadata has `isFork`. Verify: a test compares both files with the recorded run.
- [ ] AC9 The ledger rows of R7, R11 and R19 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out. Print mode is observed at AS3.

## Edge cases to pin

- A transcript with a torn last line: the valid prefix counts.
- Two messages for the same ended sub-agent before its run starts.
- A sub-agent type whose file is gone: the recorded refusal.

## Scope

Owns: subagents/resume.
Touches shared: the sub-agent transcripts beside the Session's transcript (ADR 0096) and the answers of SendMessage.
Out of scope: work that goes along to a background Session (118); the message of a teammate or of a workflow's agent (105); an isolated sub-agent whose worktree went (124); a fork of `/subtask`, which takes no message.

## Hints (may be stale)

The fault of 2.1.348 looked the transcript up under the new Session alone. `tests/fixtures/background/agent-resume-120x40.json` and `tests/fixtures/background/agent-resume-print.json` hold the same cases within one process.

## Open questions

None.
