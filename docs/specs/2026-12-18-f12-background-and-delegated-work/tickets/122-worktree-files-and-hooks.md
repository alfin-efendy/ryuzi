---
id: f12-background-and-delegated-work/122
type: story
title: "A new worktree gets its ignored files and the repository's git hooks"
status: ready-for-agent
blocked_by: []
covers: [R56, R61, R81]
areas: [worktree/setup]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 122: A new worktree gets its ignored files and the repository's git hooks

## Outcome

A worktree that Ryuzi makes can build and commit as the main checkout can: it has the ignored files that `.worktreeinclude` names, and the repository's hooks run in it. Demo path: write `.env` into `.worktreeinclude` of a repository that ignores it, run `ryuzi -w try` and find `.env` in the worktree.

## Why

Ryuzi does neither. Spec: f12-background-and-delegated-work R56, R61, R81.

- `.worktreeinclude` in the repository's root holds patterns in the form of `.gitignore`. The reference copies each file that git ignores and a pattern names into a new worktree. It skips a link, and a target that its check of write destinations refuses (chunk-nxp9v23a.js, `Cgc`).
- When `core.hooksPath` of the repository is relative, as husky sets it, the reference writes its absolute form in the main checkout into the new worktree's configuration (chunk-nxp9v23a.js, `lr`), since the relative folder is often ignored and so missing there. 2.1.347 fixed this for a value that starts with `~`.
- The reference runs no `post-checkout` hook while it makes a worktree, and Ryuzi's git does (R61).
- On stderr the reference writes `Setting up worktree <name>…` when `-w` takes longer than a second (`tests/fixtures/background/worktree-resume-120x40.json`).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` in a repository with a `.worktreeinclude` of a file, a folder, a `**` pattern, a negated one and a link, with `core.hooksPath` relative, absolute and with `~`, and with `post-checkout` and `pre-commit` hooks that write a line, when `-w`, EnterWorktree, an isolated sub-agent and `--bg -w` make a worktree and a commit is made in it, then the files, the worktree's configuration, the lines of the hooks and stderr are recorded. Verify: the new fixture tests/fixtures/background/worktree-setup-print.json exists and names 2.1.358. Cases that need a shell are marked as the header asks.
- [ ] AC2 Given a new worktree of each of the four kinds, then it holds the ignored files that the patterns name, with their content, and no other ignored file. A tracked file is never overwritten. Verify: a test per kind compares the fixture.
- [ ] AC3 Given a pattern that leads to a link, to a file outside the repository or to a target outside the new worktree, then nothing is copied for it, the worktree is made, and the debug log names the entry. Verify: a test per case.
- [ ] AC4 Given `core.hooksPath` that is relative or starts with `~`, then git in the new worktree runs the main checkout's hooks, as the recorded configuration has it, and the main checkout's own configuration is unchanged. Verify: a test makes a commit in the worktree and reads the hook's line.
- [ ] AC5 Given a `post-checkout` hook, then making a worktree does not run it, for any of the four kinds, and a later `git checkout` in the worktree does. Verify: a test counts the hook's lines.
- [ ] AC6 Given `-w` that takes longer than a second, then stderr holds `Setting up worktree <name>…` once. Given a faster one, nothing. Verify: a test with a held git.
- [ ] AC7 Given a sub-agent in such a worktree, then its metadata has the recorded `worktreeBranch`, `spawnedWithWorktree` and `worktreeCleanlyRemoved`, and a worktree that holds only copied files counts as unchanged and is removed. Verify: a test reads the file and the worktree list.
- [ ] AC8 The ledger rows of R56, R61 and R81 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS4 of the root spec: the executable in a temporary git repository, seen through the worktree list, the branches, the files and the requests.

## Edge cases to pin

- A `.worktreeinclude` that is no regular file or is not UTF-8.
- An untrusted repository: nothing is copied before the folder is trusted.
- `worktree.sparsePaths` beside a pattern outside the sparse folders.

## Scope

Owns: worktree/setup.
Touches shared: `crates/ryuzi-engine/src/adapters/output/git/worktree.rs`.
Out of scope: linked folders and the sparse checkout (R59, delivered); the WorktreeCreate hook (f10-extensions-and-hooks/13); trust and memory of a worktree (127).

## Open questions

None.
