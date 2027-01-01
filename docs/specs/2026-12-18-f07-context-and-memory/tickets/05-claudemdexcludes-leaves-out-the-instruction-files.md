---
id: f07-context-and-memory/05
type: story
title: "claudeMdExcludes leaves out the instruction files it matches"
status: ready-for-agent
blocked_by: []
covers: [R8]
areas: [context/excludes]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: claudeMdExcludes leaves out the instruction files it matches

## Outcome

The `claudeMdExcludes` setting leaves out the user, project and local instruction files that match its globs or absolute paths. Demo path: set it in the project settings and read that the matching file is absent from the request.

## Why

Nothing records the key, and Ryuzi lists it in its key order only (`crates/ryuzi-engine/src/adapters/output/settings.rs`). Spec: f07-context-and-memory R8; ADR 0026.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): the walk that loads the instruction files and the settings files `~/.ryuzi/settings.json`, `.ryuzi/settings.json` and `.ryuzi/settings.local.json` (ADR 0004, ADR 0005).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

The comparator's names map to Ryuzi's by ADR 0026 and ADR 0005: `CLAUDE.md` to `AGENTS.md`, `.claude/CLAUDE.md` to `.ryuzi/AGENTS.md`, `CLAUDE.local.md` to `AGENTS.local.md`, `.claude/rules/` to `.ryuzi/rules/` and `.claude/settings*.json` to `.ryuzi/settings*.json`. The recording uses the comparator's names, and Ryuzi's test applies Ryuzi's names to the patterns and to the files alike. The setting keeps its name `claudeMdExcludes`, as the surface list of the spec shows.

- [ ] AC1 Given the pinned reference build run through the measuring harness (see Hints), when `claudeMdExcludes` is set in the user settings, in the project settings and in the local settings, in print mode, then the instructions reminder of the request is recorded in a new fixture for these cases: a glob that matches the user, the parent, the workspace, the alternate, the rules and the local file in turn; an absolute path with forward slashes and one with backslashes; a `~/` path; a pattern that matches nothing; the key set in two sources at once; the key set while the file that it matches is imported by a file that stays; and a pattern that matches a child folder's file, before and after a `Read` in that folder. Verify: the new fixture tests/fixtures/context/claude-md-excludes-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then each file that the recording leaves out is absent from the instructions reminder and every other source stays, in the recorded order and with the recorded labels. A child folder's file that is left out does not follow the `Read` either. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R8 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/excludes.
Touches shared: none.
Out of scope: the settings sources and their merge (F09), and the managed `claudeMd` text and managed files, which no pattern leaves out and which ticket 06 records.

## Hints (may be stale)

The measuring harness is described in `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: print mode and a terminal, on loopback, with no sign-in, and nothing read under the user's home. Write the fixture in the form of `tests/fixtures/context/instruction-files-print.json`. The key is already in Ryuzi's key order; read it where the settings are loaded.

## Open questions

None.
