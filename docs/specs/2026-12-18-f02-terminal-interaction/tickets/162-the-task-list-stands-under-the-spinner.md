---
id: f02-terminal-interaction/162
type: story
title: "The task list stands under the spinner, and Ctrl+T hides it"
status: ready-for-agent
blocked_by: []
covers: [R91, R57]
areas: [screen/task-list]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 162: The task list stands under the spinner, and Ctrl+T hides it

## Outcome

A Session whose Model keeps a task list shows it under the spinner while a Turn runs and above the composer after it, and Ctrl+T hides and shows it. Demo path: let the mock Provider call TaskCreate twice and TaskUpdate once. The two tasks stand there, the first with its mark changed.

## Why

`tests/fixtures/terminal/task-list-120x40.json` records the list, its marks, the running task's words in the spinner, the count after the Turn and Ctrl+T. Ryuzi has the four task tools and draws nothing of the list, and no row of any family named it. Ctrl+T does nothing. The changelog of 2.1.354 adds: "Fixed the end of a long prompt being cut off below the task list in fullscreen mode". Spec: f02-terminal-interaction R91, R57.

## Interfaces

Consumes (exists at this ticket's base):
- The Session's task list in the engine, with each task's subject, `activeForm` and status (f12/R37).
- The spinner row, the footer and the action `app:toggleTodos` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a list of 2, 6 and 14 tasks with completed, deleted and blocked ones stands during a Turn and after it, when Ctrl+T is pressed twice, when a permission prompt opens, when a prompt of 30 lines is sent, in classic, and at 80x24, then the rows, the footer and the order are recorded. Verify: the new fixture tests/fixtures/terminal/task-list-more-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the steps of `tests/fixtures/terminal/task-list-120x40.json`, then the list, the spinner's words, the count and the footer equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given the cases of AC1, then the rows equal the recording, a long list is cut as recorded, and a long prompt above the list is whole. Verify: the same test.
- [ ] AC4 Given Ctrl+T, then the list hides and shows, the footer changes as recorded, and the choice holds or ends with the Session as recorded. Verify: the same test.
- [ ] AC5 Given a Session that is resumed with a list, then the list shows as recorded. Given a Model that is not offered the task tools, then nothing is drawn. Verify: a test for each.
- [ ] AC6 The screen-reader mode reads the list as recorded, or nothing. Verify: one case of AC1 with `--ax-screen-reader`.
- [ ] AC7 The ledger row of R91 has the state `delivered` with both fixtures and the tests, and the row of R57 loses Ctrl+T from its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: screen/task-list.
Touches shared: the spinner row and the footer.
Out of scope: the task tools (F12), which list a reopened Session has (f06-sessions-and-history/19), and TodoWrite (f08-actions-and-tools/13).

## Open questions

None.
