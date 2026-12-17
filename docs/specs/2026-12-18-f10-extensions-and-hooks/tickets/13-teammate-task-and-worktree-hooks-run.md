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
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for TeammateIdle, TaskCreated, TaskCompleted, WorktreeCreate and WorktreeRemove is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a teammate about to go idle and a task created and completed, then each event runs with the recorded stdin. Verify: a test per event compares its fixture.
- [ ] AC3 Given a WorktreeCreate hook, when a worktree is needed, then the hook creates it instead of git, and WorktreeRemove removes it. Verify: a test compares the fixture.
- [ ] AC4 The ledger rows of R22, R23 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec with a temporary workspace.

## Scope

Owns: hooks/work-events.
Touches shared: none.
Out of scope: Teams, tasks and worktrees themselves (F12).

## Open questions

None.
