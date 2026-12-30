---
id: f10-extensions-and-hooks/13
type: story
title: "Teammate, task and worktree hooks run"
status: ready-for-agent
blocked_by: []
covers: [R22, R23]
areas: [hooks/work-events]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: Teammate, task and worktree hooks run

## Outcome

TeammateIdle, TaskCreated and TaskCompleted run on their events, and WorktreeCreate and WorktreeRemove create and remove a worktree in place of the built-in handling. Demo path: configure a WorktreeCreate hook, start work in a worktree and read the hook log.

## Why

Nothing records the five events and Ryuzi runs none of them. Spec: f10-extensions-and-hooks R22, R23.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The task list tools TaskCreate and TaskUpdate (existing, `f12-background-and-delegated-work` R37).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run through the probe harness (see Hints), when a hook is configured for each of TeammateIdle, TaskCreated, TaskCompleted, WorktreeCreate and WorktreeRemove, then each event's stdin, its exit-code effects and the notices it causes are recorded as a fixture beside the existing ones in `tests/fixtures/extensions/`. A case whose hook command starts a shell runs outside the command sandbox, as the harness rules say. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a task created and a task marked completed, then TaskCreated and TaskCompleted run with the stdin the recording shows (the reference describes `task_id`, `task_subject`, `task_description`, `teammate_name` and `team_name`), and an exit code 2 stops the creation or the completion and shows stderr to the Model, as recorded. Verify: a test per event compares its fixture.
- [ ] AC3 Given a teammate about to go idle, then TeammateIdle runs with the stdin the recording shows (the reference describes `teammate_name` and `team_name`), and an exit code 2 shows stderr to the teammate and keeps it working, as recorded. Verify: a test compares the fixture. The criterion waits for `f12-background-and-delegated-work/27` (see Scope).
- [ ] AC4 Given a WorktreeCreate hook, when a worktree is needed, then the hook is run with the stdin the recording shows (the reference describes `name`, the suggested slug) and creates the worktree instead of git, Ryuzi takes the absolute path the hook prints on stdout, and an exit code other than 0 is a failed creation. Given a WorktreeRemove hook, then it runs with the stdin the recording shows (the reference describes `worktree_path`) and removes the worktree. Verify: a test per cause that the recording shows compares the fixture. The criterion waits for the worktree tickets of F12 (see Scope).
- [ ] AC5 The ledger rows of R22, R23 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec with a temporary workspace. A hook comes from the user's settings file or from a trusted workspace (ADR 0052).

## Scope

Owns: hooks/work-events.
Touches shared: none.
Out of scope: Teams, tasks and worktrees themselves (F12).
Starts after, for the criteria named, because the ticket set cannot hold an edge to another spec: `f12-background-and-delegated-work/27` for AC3 (Ryuzi has no teammate until it is done) and, for AC4, the tickets that build the worktree and its causes: `f12-background-and-delegated-work/22` (`--worktree`), `/25` (EnterWorktree and ExitWorktree) and `/26` (a sub-agent in a temporary worktree). Ryuzi creates no worktree before them. AC2 does not wait.

## Hints (may be stale)

The reference's description of each event, with its stdin keys and exit codes, is under the event's name in `chunk-j0xdkw92.js` of the reference modules (search that one file). The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`.

## Open questions

None.
