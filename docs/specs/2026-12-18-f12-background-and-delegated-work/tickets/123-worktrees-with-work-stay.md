---
id: f12-background-and-delegated-work/123
type: story
title: "A worktree that holds work or is in use is never removed"
status: ready-for-agent
blocked_by: []
covers: [R46, R58, R61]
areas: [worktree/removal-guards]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 123: A worktree that holds work or is in use is never removed

## Outcome

No way of removing a worktree takes work that somebody still needs: not that of another Session, of a run that is at work, or of a moment ago. Demo path: start a second Session inside a background Session's worktree, change a file, stop it, and press Ctrl+X twice on the first one in the agent view.

## Why

The changelog names faults in the removal of worktrees, and one of them is in Ryuzi's code. Spec: f12-background-and-delegated-work R46, R58, R61.

- 2.1.354: "Fixed deleting a background session removing its worktree along with the uncommitted changes of another stopped session that was started inside it". Ryuzi looks for another job that names the same worktree (`claimed` in `crates/ryuzi-engine/src/adapters/output/daemon/removal.rs`) and for live Sessions in it. A stopped job that was started in the folder names no worktree, so it is not seen, and Ctrl+X then discards uncommitted changes.
- 2.1.346: the same with a worktree "that another session uses".
- 2.1.339: "Fixed worktrees being removed although work had just been saved in them, a workflow was running in them, or the session was launched in them".
- 2.1.345: worktrees "staying locked after their background work ended, or being deleted when a message arrived as the subagent finished".
- 2.1.354: worktrees and branches of finished agents left behind "when several agents end at the same time".

Two smaller points of R58 are recorded: a worktree whose branch was changed is removed as well when it holds nothing (`tests/fixtures/background/worktree-resume-print.json`, print-other-branch), and the `--resume` list leaves out a Session that is in a worktree (`tests/fixtures/background/worktree-resume-120x40.json`, cut-picker).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` in a repository, when a background Session with a worktree is removed by `rm` and by Ctrl+X while a stopped Session was started in that worktree or in a folder below it, with and without uncommitted changes, and when a file is written in a worktree within the last second of its owner, then the worktree list, the files and the words are recorded. Verify: the new fixture tests/fixtures/background/worktree-removal-guards.json exists and names 2.1.358.
- [ ] AC2 Given a stopped background Session whose folder is the worktree or lies in it, when the worktree's owner is removed by `rm`, by Ctrl+X or by both consents of `rm`, then the worktree and its uncommitted changes stay, and the answer names the other Session. Verify: a test per way reads the files.
- [ ] AC3 Given a live Session, an interactive one or a print run that works in the worktree, then it stays. Verify: a test per kind, also for a print run that entered it with `path`.
- [ ] AC4 Given a workflow run or an isolated sub-agent at work in the worktree, when the shell ends, ExitWorktree is called or the cleanup of old worktrees runs, then the worktree stays. Verify: a test per way.
- [ ] AC5 Given a change that is saved or committed between the look at the worktree and its removal, then the worktree stays with the change. Verify: a test that writes at that moment, 20 times.
- [ ] AC6 Given a sub-agent's worktree whose last background command has ended, then its lock is released, and it is removed when it holds nothing. Given a message that resumes the sub-agent at that moment, then the worktree stays. Verify: a test per case.
- [ ] AC7 Given four isolated sub-agents that changed nothing and end together, then no worktree, branch or lock of theirs is left. Verify: a test runs them 10 times and reads the worktree list and the branches.
- [ ] AC8 Given a clean worktree of the Session on another branch than its own, and the `--resume` list, then Ryuzi does what the two recorded cases show. Verify: tests compare print-other-branch and cut-picker.
- [ ] AC9 The ledger rows of R46, R58 and R61 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS4 of the root spec: the executable in a temporary git repository, seen through the worktree list, the branches, the files and the requests. The removal from the agent view is observed at AS2.

## Edge cases to pin

- A job that cannot be read keeps the worktree, as today.
- Two spellings of one folder.
- A forced removal still protects tracked changes (R46).

## Scope

Owns: worktree/removal-guards.
Touches shared: `crates/ryuzi-engine/src/adapters/output/daemon/removal.rs` and `crates/ryuzi-engine/src/adapters/output/git/worktree/removal.rs`.
Out of scope: the WorktreeRemove hook (f10-extensions-and-hooks/13); mounted folders on Linux and WSL (further platforms).

## Open questions

None.
