---
id: f07-context-and-memory/04
type: story
title: "--instruction-dirs loads the instruction files of the directories it names"
status: ready-for-agent
blocked_by: []
covers: [R7]
areas: [context/instruction-dirs]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: --instruction-dirs loads the instruction files of the directories it names

## Outcome

`--instruction-dirs` loads the instruction files of the listed added directories as project sources. Demo path: run `ryuzi -p --instruction-dirs '["<dir>"]'` with an `AGENTS.md` in that directory and read the instructions reminder of the request.

## Why

Ryuzi parses `--instruction-dirs` and loads nothing from it. Spec: f07-context-and-memory R7.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when `--instruction-dirs` names a directory that holds an instruction file, with and without the added-directories switch, in print mode, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/instruction-dirs-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same invocations, then the instructions reminder of the request holds the directory's file as a project source in the recorded place. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given no switch and no `--instruction-dirs`, when an added directory holds an instruction file, then nothing of it is sent, as recorded. Verify: the same test.
- [ ] AC4 The ledger row of R7 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/instruction-dirs.
Touches shared: none.
Out of scope: `--add-dir` itself (F09).

## Hints (may be stale)

The existing test of the neighbouring behaviour is `apps/cli/tests/context.rs::the_environment_names_the_repository_and_added_directories`.

## Open questions

None.
