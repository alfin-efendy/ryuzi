---
id: f12-background-and-delegated-work/126
type: story
title: "A repository without commits is edited directly, and outside git nothing is asked in vain"
status: ready-for-agent
blocked_by: []
covers: [R54, R58]
areas: [worktree/no-base]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 126: A repository without commits is edited directly, and outside git nothing is asked in vain

## Outcome

A background Session in a fresh repository edits its folder until the first commit, and entering a worktree outside a repository is refused without a question. Demo path: run `git init`, then `ryuzi --bg "Write hello.txt"`, and find the file in the folder.

## Why

Spec: f12-background-and-delegated-work R54, R58. Ryuzi has the first two faults, by its code.

- 2.1.353: "Fixed background sessions being unable to edit files in a git repository with no commits; they now edit the folder directly until the first commit". Ryuzi closes the checkout (`closed` in `crates/ryuzi-engine/src/domain/isolation.rs`), and EnterWorktree fails for want of a base commit, so the Session is stuck.
- 2.1.354: "Fixed Claude asking you to approve entering a worktree, then failing with "Cannot enter an existing worktree", in sessions that started outside a git repository". Ryuzi asks for any `path` that is no managed worktree, and refuses after the Yes (`worktree_check` in `crates/ryuzi-engine/src/application/tools/worktree.rs`). The strings of 2.1.358 hold "Cannot enter an existing worktree: the current directory is not in a git repository."
- 2.1.354: "Fixed some healthy worktrees being refused, with advice to remove their `.git` entry, when `git` was briefly slow to answer". Ryuzi gives no such advice, but a git that fails to list its worktrees reads as "is not a registered worktree".

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a background Session writes in a repository without commits, before and after its first commit, and when EnterWorktree with `path` is called outside a repository, in the shell and in print mode, then the results and the questions are recorded. Verify: the new fixture tests/fixtures/background/worktree-no-base.json exists and names 2.1.358.
- [ ] AC2 Given a background Session in a repository without commits, then Edit and Write change the folder directly under the Session's permission rules, its sub-agents' too. Once there is a commit, the next write is refused until the Session works in a worktree, as today. Verify: a test makes the commit between two writes.
- [ ] AC3 Given a Session outside a repository, when EnterWorktree gets a `path`, then it is refused at once with the recorded sentence and no question is asked. Verify: a test in both Clients counts the questions.
- [ ] AC4 Given a registered worktree and a git that fails or does not answer for 10 s, then the worktree is not called unregistered: the call waits, or fails with words that name git, and nothing advises to change `.git`. Verify: a test with a git that fails once, one that fails always and one that is held.
- [ ] AC5 The ledger rows of R54 and R58 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS4 of the root spec: the executable in a temporary git repository, seen through the worktree list, the branches, the files and the requests.

## Edge cases to pin

- A repository whose HEAD names a branch that does not exist yet.
- A folder below the root of such a repository.

## Scope

Owns: worktree/no-base.
Touches shared: `crates/ryuzi-engine/src/domain/isolation.rs`, which 125 changes as well.
Out of scope: `-w` and isolation in a repository without commits, which fail as recorded; the WorktreeCreate hook outside git (f10-extensions-and-hooks/13).

## Open questions

None.
