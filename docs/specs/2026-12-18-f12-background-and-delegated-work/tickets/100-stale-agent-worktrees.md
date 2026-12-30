---
id: f12-background-and-delegated-work/100
type: story
title: "Clean up worktrees that no agent uses any more"
status: done
blocked_by: [26, 50]
covers: [R61, R66]
areas: [agent-worktree-cleanup]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 100: Clean up worktrees that no agent uses any more

## Outcome

A worktree that a killed process left for a sub-agent or a workflow agent is removed after a while, unless it holds work. Demo path: kill Ryuzi while an isolated sub-agent runs, set the worktree's age past the limit, start Ryuzi, and see the folder and its branch gone.

## Why

Nothing ever removes such a worktree, its branch and its lock, so they pile up in the repository. The reference cleans them in the background. Spec: f12-background-and-delegated-work R61 and R66.

## Interfaces

Consumes (exists at this ticket's base):
- Worktrees of sub-agents (from 26) and of workflow agents (from 50).
Produces (exact, because later tickets and the ledger build on it):
- `stale agent worktrees without work are removed`

## Acceptance criteria

- [x] AC1 The cleanup is recorded on a repository with seeded worktrees: old and young, clean, changed, with a commit no remote has, locked by a live and by an ended process, and one whose name is not an agent's. Verify: a new recording `worktree-cleanup-print.json` in `tests/fixtures/background/`.
- [x] AC2 An old agent worktree without work is removed with its branch; every other case of AC1 is kept. Verify: a test for each case that looks at the folder and the branch.
- [x] AC3 Only worktrees under `.ryuzi/worktrees` that carry an agent's name and that Ryuzi made are looked at, and only in a trusted Workspace. A link in one is not followed. Verify: a test with a junction to a folder outside.
- [x] AC4 The cleanup delays no start and no exit, and a failure of git is written to the debug log alone. Verify: a test with a git that does not answer.
- [x] AC5 The ledger rows of R61 and R66 name the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The published CLI in a temporary git repository with set file times.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: agent-worktree-cleanup.
Touches shared: the worktree adapter and its safe removal.
Out of scope: worktrees of `-w` and EnterWorktree, which a person made; the cleanup of transcripts (f06-sessions-and-history/14).

## Hints (may be stale)

- The place for the function is `crates/ryuzi-engine/src/adapters/output/git/worktree.rs`, beside `enter_kept`, which already takes over the lock of an ended process.
- Source: chunk-nxp9v23a.js `Pca` checks the name, the age, the lock, an untrusted root and the state of each worktree.

## Open questions

None. Decided by the orchestrator on 2026-12-29: the cleanup of f06-sessions-and-history/14 is not built, so this one runs by itself. It runs in the background after the start of a Session in a trusted repository, at most once a day for each repository; `worktree-cleanup.json` in Ryuzi's data folder holds the time of the last run. The age limit is `cleanupPeriodDays` with the reference's default of 30 days. Added in the review: it counts for the folder, for everything in it and for what git keeps about it, where the reference goes by the folder's own time alone (ADR 0087, note of 2026-12-29); in doubt a worktree stays. `remove_old` in `crates/ryuzi-engine/src/adapters/output/git/worktree/cleanup.rs` is the one function that f06-sessions-and-history/14 can call as a step of its daily cleanup, in place of the run at the start of a Session.
