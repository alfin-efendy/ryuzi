---
id: f07-context-and-memory/03
type: story
title: "Child instruction files follow Edit and Write and not Grep and Glob"
status: ready-for-agent
blocked_by: []
covers: [R5]
areas: [context/child-instructions]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: Child instruction files follow Edit and Write and not Grep and Glob

## Outcome

A child folder's instruction files and matching scoped rules follow the result of `Edit` and `Write` as they follow `Read`, once, and `Grep` and `Glob` attach none; the session-naming request carries no instruction text. Demo path: edit a file in a child folder through a print run and read the request that follows.

## Why

The `Edit` and `Write` triggers, the absence after `Grep` and `Glob`, the single copy after a repeated read and the session-naming request are compared by no test. Spec: f07-context-and-memory R5; ADR 0026.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): the `Read`, `Edit`, `Write`, `Grep` and `Glob` tools and the child folder's reminder after `Read`.
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

The fixtures' file names map to Ryuzi's by ADR 0026: `CLAUDE.md` to `AGENTS.md`, `.claude/CLAUDE.md` to `.ryuzi/AGENTS.md`, `CLAUDE.local.md` to `AGENTS.local.md` and `.claude/rules/` to `.ryuzi/rules/`. The five child markers of `tests/fixtures/context/child-instructions-after-tools-print.json` are the child folder's `AGENTS.md`, `.ryuzi/AGENTS.md`, `AGENTS.local.md`, the plain rule and the scoped rule (`paths: ["**/*.txt"]`).

- [ ] AC1 Given the cases `child-edit`, `child-edit-direct` and `child-write` of `tests/fixtures/context/child-instructions-after-tools-print.json`, run in print mode with `--permission-mode acceptEdits`, when the call is a `Read` then an `Edit`, an `Edit` with no `Read` before it, or a `Write` of a new file in `child`, then request 1 holds none of the five child markers, and the request after that call holds the five markers as reminder blocks after the tool result, in the recorded order and with the recorded block kinds. Verify: a test at the executable seam compares the cases of the fixture.
- [ ] AC2 Given the cases `child-edit`, `child-read-repeat`, `child-grep` and `child-glob` of the same fixture, when an `Edit` or a second `Read` of the same file follows the first `Read`, then neither adds a second copy of the five markers, and when `Grep` or `Glob` finds `child/a.txt`, then the next request holds no child marker. Verify: a test at the executable seam compares the cases of the fixture.
- [ ] AC3 Given the cases of `tests/fixtures/context/instruction-title-order-120x40.json` for the layout `claude-md` (the layout `agents-md` has no counterpart, because the comparator ignores a lone `AGENTS.md` and Ryuzi reads it as the primary file), when the prompt `TITLE_ORDER_PROMPT` is submitted and the scripted `Read` of `child/notes.txt` runs, then three requests are sent, the session-naming request holds the prompt and none of the instruction markers, request 2 holds the markers in the recorded source order, and request 3 holds the child and scoped reminders after the `Read` result as recorded. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 The ledger row of R5 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards. AC3 is observed at AS2 on conhost at 120x40, through the requests the mock Provider records and the `Loaded` rows. The arrival order of the session-naming request and request 2 is not compared: the fixture's eight runs show the naming request first by 1 to 2 ms, and its coverage note says they establish no fixed order or timing bound.

## Scope

Owns: context/child-instructions.
Touches shared: none.
Out of scope: the tools themselves (F08).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/context.rs` and `apps/cli/tests/terminal_context.rs`.

## Open questions

None.
