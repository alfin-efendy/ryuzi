---
id: f07-context-and-memory/28
type: story
title: "/init writes an instruction file after analysing the codebase"
status: ready-for-agent
blocked_by: []
covers: [R46]
areas: [memory/init]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: /init writes an instruction file after analysing the codebase

## Outcome

`/init` starts a prompt that analyses the codebase and writes a new instruction file. Demo path: run `/init` in a folder without one and read the prompt and the file.

## Why

Nothing records `/init`; Ryuzi lists it, and its run does nothing. Spec: f07-context-and-memory R46.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when `/init` runs in a folder without an instruction file and in one with it, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/init-command-120x40.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then the Turn starts as recorded, with the prose of the prompt Ryuzi's own (ADR 0025), and the file is written under the `AGENTS.md` name (ADR 0026). Verify: a test at the shell seam compares the fixture.
- [ ] AC3 The ledger row of R46 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent. The existing tests of the area stay as guards.

## Scope

Owns: memory/init.
Touches shared: none.
Out of scope: the tools the Turn uses (F08).

## Open questions

None.
