---
id: f07-context-and-memory/09
type: story
title: "--exclude-dynamic-system-prompt-sections moves the per-machine sections"
status: ready-for-agent
blocked_by: []
covers: [R16]
areas: [context/dynamic-sections]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: --exclude-dynamic-system-prompt-sections moves the per-machine sections

## Outcome

`--exclude-dynamic-system-prompt-sections` takes the working directory, environment information, memory paths and git status out of the system prompt and puts them into the first user message. Demo path: run with the option and compare the system field and the first message.

## Why

Nothing records the option, and Ryuzi shows it in help only. Spec: f07-context-and-memory R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when `--exclude-dynamic-system-prompt-sections` is given in print mode, alone and with a prompt option, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/exclude-dynamic-sections-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same invocations, then the system field lacks the sections and the first user message holds them in the recorded places and order. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R16 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/dynamic-sections.
Touches shared: none.
Out of scope: the content of the environment message (R20, delivered).

## Open questions

None.
