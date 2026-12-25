---
id: f12-background-and-delegated-work/81
type: story
title: "Resume a Session in the worktree it was in"
status: ready-for-agent
blocked_by: [80]
covers: [R56, R58]
areas: [worktree-resume]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 81: Resume a Session in the worktree it was in

## Outcome

A Session that was in a worktree when it ended goes on there when it is resumed. Demo path: enter a worktree in the shell, exit and keep it, run `ryuzi --resume <id>`, and see the worktree as the working directory.

## Why

Ryuzi does not restore the worktree on resume, so the next edits reach the folder the Session was launched from. Spec: f12-background-and-delegated-work R56 and R58.

## Interfaces

Consumes (exists at this ticket's base):
- `the interactive shell offers EnterWorktree and ExitWorktree` (from 80).
Produces (exact, because later tickets and the ledger build on it):
- `a resumed Session returns to the worktree it was in`

## Acceptance criteria

- [ ] AC1 The reference is recorded in print mode and in the shell: a Session that entered a worktree is resumed with the worktree kept, with the worktree deleted, and after ExitWorktree. Verify: new recordings `worktree-resume-print.json` and `worktree-resume-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 A resumed Session starts in the kept worktree and may leave it with ExitWorktree as recorded. Verify: tests in `apps/cli/tests/print/worktree_tools.rs` and `apps/cli/tests/terminal_sessions.rs`.
- [ ] AC3 With the worktree gone or already left, the Session starts where the recording starts it and says what the recording says. Verify: a test for each case.
- [ ] AC4 A folder that is no registered worktree of the repository, or that is reached through a link, is not entered. Verify: a unit test with a changed journal.
- [ ] AC5 The ledger rows of R56 and R58 name the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The published CLI in a temporary git repository against the offline Provider.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: worktree-resume.
Touches shared: the Session journal's reader and writer.
Out of scope: a stopped background Session (75); the general journal format (F06).

## Hints (may be stale)

- The function to change most is the one that sets the working directory at a resume. The state it needs is known where EnterWorktree and ExitWorktree finish.
- The source names that state `activeWorktreeSession`.

## Open questions

None.
