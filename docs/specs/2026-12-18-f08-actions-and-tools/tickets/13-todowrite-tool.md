---
id: f08-actions-and-tools/13
type: story
title: "TodoWrite replaces the checklist where its gates allow"
status: ready-for-agent
blocked_by: []
covers: [R21]
areas: [tools/todo-write]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: TodoWrite replaces the checklist where its gates allow

## Outcome

The TodoWrite tool replaces the Session's checklist of `todos` and shows it, offered in place of the task tools when `CLAUDE_CODE_ENABLE_TASKS` is false, where `CLAUDE_CODE_ENABLE_TODO_TOOLS`, the Model and `todoFeatureEnabled` allow. Demo path: call TodoWrite with each gate and compare the result and the screen with the recordings.

## Why

Nothing in the repository records TodoWrite or its gates, and Ryuzi does not offer it. Spec: f08-actions-and-tools R21.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's TodoWrite, its input and each gate is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each combination of the gates, then TodoWrite is offered or not as recorded. Verify: a test at the print seam compares the fixtures.
- [ ] AC3 Given a call with `todos`, then the result text and the checklist shown equal the recordings. Verify: a test at the shell seam compares the fixtures.
- [ ] AC4 The ledger row of R21 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out.

## Scope

Owns: tools/todo-write.
Touches shared: the tool registry (one entry).
Out of scope: the task tools (F12).

## Open questions

None.
