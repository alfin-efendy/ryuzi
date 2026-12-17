---
id: f07-context-and-memory/07
type: story
title: "Instruction files over the size limits raise a warning"
status: ready-for-agent
blocked_by: []
covers: [R10]
areas: [context/size-warning]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: Instruction files over the size limits raise a warning

## Outcome

An instruction file over the per-file character limit, or instruction files over the total limit, raise the warning the reference shows. Demo path: start in a folder with an oversized `AGENTS.md` and read the warning.

## Why

Nothing records the warning, and Ryuzi writes none. Spec: f07-context-and-memory R10.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when an instruction file is over the per-file limit and the files together are over the total limit, interactive and in print mode, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/instruction-size-warning-120x40.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi starts in the same folders, then the warning, its text and its place equal the recording, with the prose of Ryuzi's own (ADR 0025). Verify: a test at the shell seam compares the fixture.
- [ ] AC3 The ledger row of R10 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent. The existing tests of the area stay as guards.

## Scope

Owns: context/size-warning.
Touches shared: none.
Out of scope: the limits of anything but instruction files.

## Open questions

None.
