---
id: f07-context-and-memory/30
type: story
title: "Auto memory reads and saves the project memory folder"
status: draft
blocked_by: []
covers: [R42]
areas: [memory/auto]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: Auto memory reads and saves the project memory folder

## Outcome

The model reads the `MEMORY.md` index of the project's auto-memory folder into the context and saves memories there, as `autoMemoryEnabled`, `autoMemoryDirectory` and their switches decide; the Memory panel shows the auto-memory switch and the folder row. Demo path: none until the owner changes ADR 0055.

## Why

Ryuzi has no auto memory (ADR 0055); the fixtures record only where the folder is made. Spec: f07-context-and-memory R42.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the owner has changed ADR 0055 to allow auto memory, when a Session runs, then the request, the folder and the panel rows equal a recording that this story first makes. Verify: waits for the owner's change, which restates this criterion.

## Test seam

No test yet: a placeholder until ADR 0055 changes; its criteria are then restated with tests at the executable and shell seams.

## Scope

Owns: memory/auto.
Touches shared: none.
Out of scope: everything until the owner changes ADR 0055; the memory store tools (F08).

## Open questions

- ADR 0055 omits auto memory until the owner changes it. This story is rewritten, and set `ready-for-agent`, when the owner rules.
