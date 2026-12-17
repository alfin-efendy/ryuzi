---
id: f07-context-and-memory/24
type: story
title: "The conversation compacts itself when the context fills"
status: ready-for-agent
blocked_by: []
covers: [R37]
areas: [compaction/automatic]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: The conversation compacts itself when the context fills

## Outcome

The conversation compacts itself when the context fills, at the window that the settings, the environment variables and the Model give, unless automatic compaction is off. Demo path: fill a small window with the mock Provider and watch the summary request.

## Why

Nothing records automatic compaction, and Ryuzi has none. Spec: f07-context-and-memory R37.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when the context reaches the window, with the setting and the variable that turn it off, in print mode and interactive, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/auto-compact-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when the same Turns run, then the summary request is sent at the recorded point and the next request starts with the summary, as for `/compact`. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given automatic compaction is off, when the context fills, then nothing is summarized, as recorded. Verify: the same test.
- [ ] AC4 The ledger row of R37 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards. The screen is observed at AS2.

## Scope

Owns: compaction/automatic.
Touches shared: none.
Out of scope: `/autocompact` (25), idle compaction (26), the background summary (27).

## Hints (may be stale)

Risk medium: it changes the Turn loop, which F05 owns.

## Open questions

None.
