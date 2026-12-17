---
id: f07-context-and-memory/29
type: story
title: "Enter on a Memory panel row opens the file in the editor"
status: draft
blocked_by: [22]
covers: [R33]
areas: [memory/editor]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: Enter on a Memory panel row opens the file in the editor

## Outcome

Enter on a file row of the Memory panel opens that file in the editor of `$VISUAL` or `$EDITOR`, creating an empty file when it is missing. Demo path: none until the owner changes ADR 0055.

## Why

Ryuzi opens no editor, and ADR 0055 omits editing until the owner changes it. Spec: f07-context-and-memory R33.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The Memory panel and its file rows (from 22)
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the owner has changed ADR 0055 to allow editing, when Enter is pressed on a file row, then the editor opens that file as recorded in `tests/fixtures/context/memory-panel-empty-120x40.json`, and a missing file is created empty. Verify: waits for the owner's change, which restates this criterion.

## Test seam

No test yet: a placeholder until ADR 0055 changes; its criterion is then restated with a test at the shell seam.

## Scope

Owns: memory/editor.
Touches shared: none.
Out of scope: everything until the owner changes ADR 0055.

## Open questions

- ADR 0055 omits editing until the owner changes it. This story is rewritten, and set `ready-for-agent`, when the owner rules.
