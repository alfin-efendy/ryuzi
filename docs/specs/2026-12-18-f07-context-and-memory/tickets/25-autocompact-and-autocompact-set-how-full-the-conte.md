---
id: f07-context-and-memory/25
type: story
title: "/autocompact and --autocompact set how full the context gets"
status: ready-for-agent
blocked_by: [24]
covers: [R38]
areas: [compaction/automatic]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: /autocompact and --autocompact set how full the context gets

## Outcome

`/autocompact` and `--autocompact` set how full the context gets before it is summarized, `auto` or at least 100k tokens. Demo path: run `ryuzi --autocompact 150000` and read the point at which it summarizes.

## Why

Nothing records the command or the option, and Ryuzi lists the command and shows the option in help only. Spec: f07-context-and-memory R38.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- Automatic compaction and its window (from 24)
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when `/autocompact` and `--autocompact` are given `auto`, 100k, a smaller value and a bad value, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/autocompact-command-120x40.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then the command's screen, its refusal and the summary point equal the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 The ledger row of R38 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent. The existing tests of the area stay as guards.

## Scope

Owns: compaction/automatic.
Touches shared: none.
Out of scope: automatic compaction itself (24).

## Open questions

None.
