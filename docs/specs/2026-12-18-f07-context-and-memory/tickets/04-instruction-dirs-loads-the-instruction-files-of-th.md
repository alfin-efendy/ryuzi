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

`--instruction-dirs` loads the instruction files of the directories it names as project sources, in the cases that the recording shows. Demo path: run `ryuzi -p "hi" --instruction-dirs '["<dir>"]'` with an `AGENTS.md` in that directory and read the instructions reminder of the request.

## Why

Ryuzi accepts `--instruction-dirs` as a hidden option (`tests/fixtures/cli/hidden-options.json`) and loads nothing from it. Nothing records it. Spec: f07-context-and-memory R7; ADR 0026.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): the walk that loads the instruction files of a folder, and the variable `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD` that makes `--add-dir` folders load their instruction files (ADR 0026).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

The comparator's names map to Ryuzi's by ADR 0026 and ADR 0004: `CLAUDE.md` to `AGENTS.md`, `.claude/CLAUDE.md` to `.ryuzi/AGENTS.md`, `CLAUDE.local.md` to `AGENTS.local.md`, `.claude/rules/` to `.ryuzi/rules/` and `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD` to `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD`. The recording uses the comparator's names and Ryuzi's test uses Ryuzi's.

- [ ] AC1 Given the pinned reference build run through the measuring harness (see Hints), when a folder `X` outside the workspace holds the files that the walk reads in a folder (its instruction file, its alternate file, a rule, its local file and one `@` import), then the instructions reminder of the print request is recorded in a new fixture for these invocations: `--instruction-dirs '["X"]'` alone; the same with `--add-dir X`; the same with `--add-dir Y` for another folder `Y` that holds an instruction file; `--add-dir X` with the added-directories variable set and no option; a relative path in the list; and a value that is not a JSON list of strings (its stderr and exit status). Verify: the new fixture tests/fixtures/context/instruction-dirs-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same invocations, then the instructions reminder holds the files of `X` as project sources, in the recorded places and order, and holds nothing of `Y` unless the recording shows it. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given the invalid value of the fixture, when Ryuzi runs it, then its stderr and exit status equal the recording after the identity substitution of ADR 0003, and no request is sent unless the recording shows one. Verify: the same test.
- [ ] AC4 The ledger row of R7 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards, among them the case that an added directory's instruction file is not sent without the switch and without the option.

## Scope

Owns: context/instruction-dirs.
Touches shared: none.
Out of scope: `--add-dir` itself (F09).

## Hints (may be stale)

The existing test of the neighbouring behaviour is `apps/cli/tests/context.rs::the_environment_names_the_repository_and_added_directories`. The measuring harness is described in `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: print mode and a terminal, on loopback, with no sign-in, and nothing read under the user's home. Write the fixture in the form of `tests/fixtures/context/environment-git-add-dir-print.json`.

## Open questions

None.
