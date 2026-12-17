---
id: f07-context-and-memory/11
type: story
title: "--append-subagent-system-prompt appends text to every sub-agent's prompt"
status: ready-for-agent
blocked_by: [10]
covers: [R18]
areas: [context/subagent-prompt]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: --append-subagent-system-prompt appends text to every sub-agent's prompt

## Outcome

`--append-subagent-system-prompt` and its file form append text to the system prompt of every sub-agent in print mode, and a missing file ends the run with the recorded message. Demo path: run a print turn that starts a sub-agent and read the sub-agent's request.

## Why

Nothing records the options, and Ryuzi parses the hidden options and appends nothing. Spec: f07-context-and-memory R18.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when the option and its file form are given and a sub-agent starts, also nested, in print mode, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/subagent-system-prompt-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same invocations, then the sub-agent request, and the nested one, end with the appended text in the recorded place. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given a missing file, when the option runs, then stderr and the exit status equal the recording. Verify: the same test.
- [ ] AC4 The ledger row of R18 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/subagent-prompt.
Touches shared: none.
Out of scope: running sub-agents (F12).

## Open questions

None.
