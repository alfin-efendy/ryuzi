---
id: f12-background-and-delegated-work/80
type: story
title: "Enter and leave a worktree from the shell"
status: ready-for-agent
blocked_by: [25]
covers: [R58]
areas: [worktree-shell]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 80: Enter and leave a worktree from the shell

## Outcome

In the interactive shell the Model can enter and leave a worktree, and a person who exits from a worktree is asked whether to keep it. Demo path: in a repository say "work in a worktree", see the shell move there, exit, and choose to keep or remove it.

## Why

Print mode and background Sessions have EnterWorktree and ExitWorktree. The interactive shell offers neither and asks nothing at exit. Spec: f12-background-and-delegated-work R58.

## Interfaces

Consumes (exists at this ticket's base):
- EnterWorktree and ExitWorktree, with their refusals and safe removal (from 25).
Produces (exact, because later tickets and the ledger build on it):
- `the interactive shell offers EnterWorktree and ExitWorktree`
- `the shell asks at exit about a worktree it entered`

## Acceptance criteria

- [ ] AC1 The interactive reference is recorded: both tools' calls with their rows and the folder the shell shows, then the exit question for a clean worktree, one with a changed file and one with a commit, each answered with keep, with remove and with Escape, and for a launch with `-w`. Verify: a new recording `worktree-shell-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 The shell offers both tools and moves the Session's working directory as print mode does. The header, the footer and the next `!` command use the new folder as recorded. Verify: a unit test in `apps/cli/src/adapters/input/tui/tests/` and an AS2 test on conhost (ADR 0001).
- [ ] AC3 The exit question appears when the recording shows it and says what would be lost. Remove deletes the worktree and its branch only after that choice. Keep and Escape delete nothing. Verify: AS2 tests in `apps/cli/tests/terminal_exit.rs` that look at the folder and the branch after the exit.
- [ ] AC4 A worktree that cannot be removed stays, and the shell says where. Verify: a test with a lock another owner holds.
- [ ] AC5 The ledger row of R58 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

Conhost tests in a temporary git repository, and the shell's unit seam.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: worktree-shell.
Touches shared: the tool offer and the shell's exit.
Out of scope: the choices of the question about a tmux session; the WorktreeCreate and WorktreeRemove hooks (F10); returning to the worktree on resume (81).

## Hints (may be stale)

- The gate to open is in `crates/ryuzi-engine/src/application/tools/judgement.rs`, at the check with `worktree::is_tool`.
- The exit question comes beside `ask_background_exit` in `conversation/background.rs`.
- Source: chunk-7efwbsvy.js holds `Keep worktree`, `Remove worktree` and the words on what would be lost; chunk-706v46py.js holds the tools.

## Open questions

None.
