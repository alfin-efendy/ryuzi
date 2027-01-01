---
id: f06-sessions-and-history/19
type: story
title: "The task list after a reopen, in a second Session and after /clear"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [sessions/reopen-state]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: The task list after a reopen, in a second Session and after /clear

## Outcome

A Session's task list survives a resume, is separate in a second Session and is handled by `/clear` as recorded. Demo path: make two tasks, reopen the Session and compare the list with the fixture.

## Why

Nothing records which task list survives a resume, a second Session and `/clear`. Spec: f06-sessions-and-history R40. The permission modes after a reopen (R39) are ticket 21's.

R40 covers the list of whichever tool family the reference offers for a Model. Ryuzi has the four task tools, and this ticket builds their part. TodoWrite's list follows once f08-actions-and-tools/13 has built that tool.

Static reading of the reference, which the recording confirms or corrects: `/clear` moves the task list to the new Session (chunk-6sn3r9zx.js, `task_list_clear_move`).

## Interfaces

Consumes (exists at this ticket's base):
- The reopen paths `--resume`, `--continue`, forks and `/resume` (existing).
- The four task tools `TaskCreate`, `TaskGet`, `TaskList` and `TaskUpdate`, offered by Model and by `RYUZI_ENABLE_TASKS`, and a Session task list that a reopen reads back (existing, `tests/fixtures/selection/task-tools-offer-by-model.json`).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The task list across a resume, a second Session and `/clear` is recorded as tests/fixtures/sessions/resume-task-list-120x40.json. The cases make a list of two tasks in a Session (the mock calls the task tools, with `CLAUDE_CODE_ENABLE_TASKS` set), then (a) `--resume` and `--continue` of that Session and a fork of it, (b) a second Session in the same project, (c) `/clear` in the Session, the list in the new Session, and a `--resume` of the Session before it. Each case names the list as the tool and the screen show it, and the files in the profile that hold it. Verify: manual: the fixture exists and `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given a Session with a task list, when it is resumed, continued or forked, when a second Session starts and when `/clear` runs, then the list that the tool returns and the screen shows equals tests/fixtures/sessions/resume-task-list-120x40.json in each Session, and a change in the second Session does not change the first Session's list. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 The ledger row of R40 in `ledger.md` has the state `partial` with the new tests as proof and the gap "TodoWrite's list, after f08-actions-and-tools/13". `make docs-index` has been run and `index.md` committed. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/reopen-state.
Touches shared: the task tools of F08 and F12, which this ticket only reads.
Out of scope: the permission modes after a reopen (21), the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
