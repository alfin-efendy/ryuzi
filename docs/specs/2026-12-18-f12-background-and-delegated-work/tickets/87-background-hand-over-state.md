---
id: f12-background-and-delegated-work/87
type: story
title: "Hand over what the person set in the shell"
status: ready-for-agent
blocked_by: [20, 86]
covers: [R49]
areas: [background-hand-over]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 87: Hand over what the person set in the shell

## Outcome

`/background` moves the Session with what the person set in it, and says what running work ended. Demo path: allow a command for the Session, add a folder, type `/background run it again`, and see the background Session run it without asking.

## Why

The background Session starts without the rules and folders added for the Session, its task list and its Session-only effort. Pasted pictures of a `/bg` prompt are lost, and running work ends without a word to the Model. Spec: f12-background-and-delegated-work R49.

## Interfaces

Consumes (exists at this ticket's base):
- The hand-over (from 20).
- `the exit question offers to move the Session to the background` (from 86).
Produces (exact, because later tickets and the ledger build on it):
- `a handed-over Session keeps the permissions, folders, tasks and effort of the shell`

## Acceptance criteria

- [ ] AC1 The reference is recorded: `/background` after a rule allowed for the Session, a folder added, a task list, a Session-only effort, a prompt with a pasted picture, a running background command and sub-agent, and in the middle of a streamed reply. Verify: a new recording `slash-background-state-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 The background Session has the rules and folders of the shell, and no more. A rule the person did not allow for the Session is asked for. Verify: tests in `apps/cli/tests/background/slash.rs` with one allowed and one other command.
- [ ] AC3 The task list, the Session-only effort and the pictures of the prompt reach the background Session. Verify: a test that reads its first request at the offline Provider.
- [ ] AC4 The background Session is told of work that ended with the shell, and goes on from a reply that was cut off, as AC1 recorded. Verify: a test for each in `slash.rs`.
- [ ] AC5 What is handed over reaches the service on its authenticated pipe and is written to no file other users can read. Verify: a test that reads the job folder after the hand-over.
- [ ] AC6 The ledger row of R49 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

Conhost tests with a service of the test's own profile (ADR 0001).

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: background-hand-over.
Touches shared: the launch request to the service.
Out of scope: asking again after a crash of a handed-over Turn (f06-sessions-and-history); a worktree of the shell (75, 81); the `continued-in` record (F01).

## Hints (may be stale)

- The function to change most is `handed_launch` in `apps/cli/src/adapters/input/tui/conversation/hand_over.rs`; `keep_command` and `answer_unanswered` are beside it.
- Source: chunk-fmwk1yd3.js `zLo` names what is handed over; chunk-5gvh4fmz.js holds the cut-off reply.

## Open questions

None.
