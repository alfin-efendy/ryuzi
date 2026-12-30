---
id: f06-sessions-and-history/19
type: story
title: "Permission modes and the task list after a reopen"
status: draft
blocked_by: []
covers: [R39, R40]
areas: [sessions/reopen-state]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: Permission modes and the task list after a reopen

## Outcome

A reopened Session starts in the permission mode the reference picks, and its task list survives a resume, is separate in a second Session and is handled by `/clear` as recorded. Demo path: reopen after each case and compare with the fixtures.

## Why

The modes after print Turns, plan dialog choices and write choices are compared by no test, and nothing records which task list survives a resume, a second Session and `/clear`. Spec: f06-sessions-and-history R39, R40.

The recorded modes of the existing fixtures (research/register.md, "Permission modes across `--resume`..."), with the recording's Provider-independent facts:

- After a print Turn in `acceptEdits` an interactive `--resume` starts in `default`. After a print Turn in `plan` it starts in `plan`. The print journal holds no `mode` record in either.
- The plan dialog's `1. Yes, and switch to default (ask each time) for this session` switches to `default`. `2. No` keeps `plan`. `--resume` after each restores the mode the Session ended in.
- Choice 2 at the Write prompt switches the Session to `acceptEdits`. `--continue`, `--resume` and both forks reopen in `acceptEdits`. The `/resume` picker reopens in `default`. `--resume --permission-mode plan` reopens in `plan`.
- A reopen makes no request.
- The comparator's interactive default is auto mode, which Ryuzi does not offer (ADR 0025). The recordings were made with auto mode disabled in the user settings, so they carry no auto mode.
- A resumed Session's journal alone never puts the shell back in `bypassPermissions` (ADR 0025, amended 2026-12-17). No recording covers it, and this ticket keeps it unchanged.

## Interfaces

Consumes (exists at this ticket's base):
- The reopen paths `--resume`, `--continue`, forks and `/resume`, with the mode that Ryuzi restores today (existing, `tests/fixtures/sessions/resume-permission-mode-120x40.json` is compared by tests).
- The four task tools `TaskCreate`, `TaskGet`, `TaskList` and `TaskUpdate`, offered by Model and by `RYUZI_ENABLE_TASKS`, and a Session task list that a reopen reads back (existing, `tests/fixtures/selection/task-tools-offer-by-model.json`).
- TodoWrite, which the spec's R40 names as the tool of the list (f08-actions-and-tools/13, a ticket of another spec; Ryuzi does not offer it at this ticket's base). See Open questions.

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The task list across a resume, a second Session and `/clear` is recorded as tests/fixtures/sessions/resume-task-list-120x40.json, beside the four mode fixtures `tests/fixtures/sessions/resume-mode-after-print-120x40.json`, `tests/fixtures/sessions/resume-mode-after-plan-dialog-120x40.json`, `tests/fixtures/sessions/resume-mode-after-write-120x40.json` and `tests/fixtures/sessions/resume-permission-modes-120x40.json`. The cases make a list of two tasks in a Session (the mock calls the task tools, with `CLAUDE_CODE_ENABLE_TASKS` set), then (a) `--resume` and `--continue` of that Session and a fork of it, (b) a second Session in the same project, (c) `/clear` in the Session and a `--resume` of the Session before it. Each case names the list as the tool and the screen show it, and the files in the profile that hold it. Verify: manual: the fixture exists and `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given a Session after print Turns, a plan dialog choice or a write choice, when it is reopened by each path of the four fixtures, then the mode shown in the footer and the mode of the next prompt equal each recording, and no request is sent by the reopen. Verify: a test at the shell seam compares the four fixtures.
- [ ] AC3 Given a Session with a task list, when it is resumed, a second Session starts and `/clear` runs, then the list that the tool returns and the screen shows equals tests/fixtures/sessions/resume-task-list-120x40.json, and the first Session's list is not changed by the second. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 The ledger rows of R39 and R40 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run and `index.md` committed. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Edge cases to pin

- A resumed Session never restores `bypassPermissions` from the journal (ADR 0025). The existing tests keep passing.

## Scope

Owns: sessions/reopen-state.
Touches shared: the task tools of F08 and F12, which this ticket only reads.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01), the modes themselves (F08) and the other rows of this family.

## Open questions

- 1. Which tool's list does R40 cover? The spec's note names TodoWrite (F08), which Ryuzi does not offer until f08-actions-and-tools/13 lands, while Ryuzi's four task tools exist now and the reference offers them by Model. Recommended answer: R40 covers both lists. AC1 and AC3 record and test the task tools now, and a second criterion for TodoWrite is added once f08-actions-and-tools/13 has landed.
