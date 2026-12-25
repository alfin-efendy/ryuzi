---
id: f12-background-and-delegated-work/86
type: story
title: "List all running work at exit and offer to move it"
status: ready-for-agent
blocked_by: [20, 33, 80]
covers: [R36, R73]
areas: [background-exit-dialog]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 86: List all running work at exit and offer to move it

## Outcome

The question at exit names every kind of work that would stop and offers to move the Session to the background. Demo path: with a recurring job set, press Ctrl+C twice, choose `Move to background and exit`, and find the Session in `ryuzi agents`.

## Why

Ryuzi's question lists shells and moved MCP calls alone and has two choices. With only a scheduled job left, the shell exits without a word and the job is lost. The recordings show the job in the list and a third choice. Spec: f12-background-and-delegated-work R36 and R73.

## Interfaces

Consumes (exists at this ticket's base):
- The hand-over of a shell to a background Session (from 20).
- The scheduled jobs of a Session (from 33).
- `the shell asks at exit about a worktree it entered` (from 80).
Produces (exact, because later tickets and the ledger build on it):
- `the exit question offers to move the Session to the background`

## Acceptance criteria

- [ ] AC1 What the present recordings leave out is recorded: the question with a running sub-agent, Monitor and workflow, with two kinds at once, with a pending wake-up and with a one-shot job; and what becomes of a shell, a job and a moved MCP call after the second choice. Verify: a new recording `exit-dialog-kinds-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 The question appears for a scheduled job and draws its row, its three choices and its keys as `cron-fire-120x40.json` and `bg-mcp-task-tty-120x40.json` record them. Verify: a unit test beside `background_exit.rs` that compares both screens.
- [ ] AC3 The other kinds of work are listed, or left out, as AC1 recorded. Verify: a unit test for each kind.
- [ ] AC4 The second choice hands the Session to the service and exits, as `exit-stop-control-120x40.json` records it from its step `select-stop` on. When the service does not take the Session, the shell stays open and says so. Verify: an AS2 test in `apps/cli/tests/background/slash.rs` that finds the Session in the list, and a test with a service that refuses.
- [ ] AC5 With background Sessions switched off, the question has the choices the source gives it. Verify: a unit test with `RYUZI_DISABLE_AGENT_VIEW`.
- [ ] AC6 The ledger rows of R36 and R73 name the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The shell's unit seam, and conhost tests with a service of the test's own profile (ADR 0001).

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: background-exit-dialog.
Touches shared: the hand-over of `/background`.
Out of scope: what the hand-over carries (87); the exit question about a worktree (80); keeping a shell command alive after the exit, unless AC1 shows it.

## Hints (may be stale)

- The functions to change most are `Dialog::open` in `background_exit.rs` and `ask_background_exit` in `conversation/background.rs`.
- The recorded row of a job is `scheduled task · every minute · Say the tick word.`
- `conversation/hand_over.rs` holds the hand-over that `/background` uses.

## Open questions

None.
