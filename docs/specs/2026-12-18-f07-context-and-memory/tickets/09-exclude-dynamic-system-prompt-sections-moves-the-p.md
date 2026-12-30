---
id: f07-context-and-memory/09
type: story
title: "--exclude-dynamic-system-prompt-sections moves the per-machine sections"
status: ready-for-agent
blocked_by: [08]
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

`--exclude-dynamic-system-prompt-sections` takes the per-machine sections out of the system prompt and puts them into the first user message, as the recording shows. Demo path: run with the option and compare the system field and the first message with a run without it.

## Why

Nothing records the option, and Ryuzi shows it in help only. The option's help text names the sections: working directory, environment information, memory paths and git status. Spec: f07-context-and-memory R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): the system field builder with the three blocks of ADR 0044, the environment message and the git context reminder.
- The system prompt builder as ticket 08 leaves it, with its language section (from 08). The edge is the order of one shared file; nothing else is consumed.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run through the measuring harness (see Hints), when `--exclude-dynamic-system-prompt-sections` is given in print mode, in a git repository and in a folder that is not one, alone, with `--system-prompt` and with `--append-system-prompt`, each with a run that lacks the option as its control, then the system field and the first user message are recorded in a new fixture, with the sections that moved and their places and order. Verify: the new fixture tests/fixtures/context/exclude-dynamic-sections-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same invocations, then each section that Ryuzi's system prompt has at this ticket's base and that the recording moves is absent from the system field and present in the first user message in the recorded place and order, and the three blocks and their cache markers stay as ADR 0044 sets them. The sections' sentences are Ryuzi's own (ADR 0025), so the test compares each by the facts it carries: the working directory, the repository state, the platform, the Model and the git status. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R16 in `ledger.md` has the state `delivered` with the new test as proof and no gap, or, when the recording moves a memory paths section that Ryuzi does not have yet, the state `partial` with a gap that names that section. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards, among them the three blocks and the joins of the prompt options.

## Scope

Owns: context/dynamic-sections.
Touches shared: the system prompt builder (one change), which 08 and 10 to 12 also change; 08 comes first, 10 follows.
Out of scope: the content of the environment message (R20, delivered). The memory paths section, which Ryuzi has only once auto memory exists (ticket 30).

## Hints (may be stale)

The measuring harness is described in `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: print mode and a terminal, on loopback, with no sign-in, and nothing read under the user's home. Write the fixture in the form of `tests/fixtures/context/system-prompt-options-print.json`. The git reminder is recorded in print mode by `tests/fixtures/context/environment-git-add-dir-print.json`.

## Open questions

None.
