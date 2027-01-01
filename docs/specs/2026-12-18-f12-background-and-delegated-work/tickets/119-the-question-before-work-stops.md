---
id: f12-background-and-delegated-work/119
type: story
title: "Moving to the background asks before it stops work and keeps what it cannot save"
status: ready-for-agent
blocked_by: [118]
covers: [R49]
areas: [handover/question]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 119: Moving to the background asks before it stops work and keeps what it cannot save

## Outcome

`/background` names the work that cannot go along and asks first, a conversation that was never saved stays open and says why, and the Session's worktree goes along. Demo path: start a workflow, run `/background`, read `Background this session?` and choose `Stay`.

## Why

Ryuzi moves without a question where the reference asks `Background this session?` with `1. Background anyway` and `2. Stay` (`tests/fixtures/background/slash-background-state-120x40.json`, work-stops and work-stay). Spec: f12-background-and-delegated-work R49.

- 2.1.352: "Fixed moving a session to the background, with `←`, `/background` or the exit dialog, losing a conversation that was never saved to disk; the session now stays open and says why". In Ryuzi the background Session's process reads the conversation from the journal that it is given, so a journal that could not be written would lose it.
- 2.1.353: "Changed `/background` to ask first when a running sandboxed command would lose its network access". That part waits for a real sandbox, which is deferred until after the first release (product-parity/D52).
- After Left in a `-w` worktree the reference gives the worktree's lock to the background Session and names the worktree in its job (`tests/fixtures/background/agent-view-leaving-120x40.json`, worktree). Ryuzi's job names it as its folder alone, so its removal leaves the worktree and the lock of an ended process.
- A handed-over Turn whose process crashes is asked again in the reference (`--reply-on-resume` stays in the job), and waits idle in Ryuzi.

## Interfaces

Consumes (exists at this ticket's base):
- `what of a Session's work goes along to the background and what ends` (from 118)
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the folder of the Session's transcript is not writable and the person uses `/background`, Left and the exit question, and when `/background` is used in a `-w` worktree and in one that EnterWorktree made, then the screens, the jobs, the lock and the worktree list are recorded. Verify: the new fixture tests/fixtures/background/handover-question-358-120x40.json exists and names 2.1.358.
- [ ] AC2 Given a Monitor, a workflow, a teammate or a moved tool server call at work, when `/background` is used, then the question of the recording stands with what will stop, what goes along and the two choices. `Stay` and Escape change nothing. Given work that all goes along, then nothing is asked. Verify: a test compares work-stops and work-stay.
- [ ] AC3 Given a conversation that Ryuzi could not save, when any of the three ways is used, then the shell stays open, the work goes on and the recorded reason is shown. Verify: a test with a journal that cannot be written, per way.
- [ ] AC4 Given a Session in a worktree that it owns, when it moves, then the job names the worktree and its branch, the lock names the background Session's process, `rm` removes it under the rules of R46, and the shell leaves it alone. Verify: a test per way reads the lock and the job.
- [ ] AC5 Given a Turn that was handed over, when the background Session's process crashes before its reply, then the restarted one asks for the reply again, once. Verify: a test ends the process during a held reply and counts the requests.
- [ ] AC6 Given Left with a picture in a waiting prompt, then the picture goes along with the prompt as recorded (`tests/fixtures/background/slash-background-state-120x40.json`, left-picture). Verify: a test reads the request.
- [ ] AC7 The ledger row of R49 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS4 and AS5 of the root spec: background Sessions in a temporary profile and repository, seen through the executable, the jobs and the processes. The screens are compared at AS2.

## Edge cases to pin

- Once a real sandbox exists (after the first release, product-parity/D52), a sandboxed command that would lose its network is named in the question as well.
- A second `/background` while the question stands.
- A name that the Session has goes into its job.

## Scope

Owns: handover/question.
Touches shared: `apps/cli/src/adapters/input/tui/conversation/hand_over.rs` and the job record of ADR 0089.
Out of scope: continuing an interrupted Turn in general (f06-sessions-and-history/17); how a worktree is removed (123).

## Open questions

None.
