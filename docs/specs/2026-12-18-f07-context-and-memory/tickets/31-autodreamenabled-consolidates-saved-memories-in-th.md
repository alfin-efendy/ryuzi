---
id: f07-context-and-memory/31
type: story
title: "autoDreamEnabled consolidates saved memories in the background"
status: draft
blocked_by: [30]
covers: [R44]
areas: [memory/consolidation]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: autoDreamEnabled consolidates saved memories in the background

## Outcome

`autoDreamEnabled` turns the background consolidation of saved memories on or off. Demo path: none until auto memory exists.

## Why

Nothing records the consolidation, and Ryuzi has none (ADR 0055). Spec: f07-context-and-memory R44.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- Auto memory and its folder (from 30)
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given auto memory exists, when `autoDreamEnabled` is true and false, then the consolidation runs or not as a recording that this story first makes. Verify: waits for 30 and the owner's change of ADR 0055, which restate this criterion.

## Test seam

No test yet: a placeholder until auto memory exists; its criteria are then restated with a test at the executable seam.

## Scope

Owns: memory/consolidation.
Touches shared: none.
Out of scope: everything until 30 is built.

## Open questions

- Waits for the owner's change of ADR 0055 and for 30.
