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

The `Edit` and `Write` triggers, the absence after `Grep` and `Glob`, the single copy after a repeated read and the title request are compared by no test. Spec: f07-context-and-memory R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/context/child-instructions-after-tools-print.json`, when each recorded tool call runs in print mode, then request 1 holds no child marker and the request after `Read`, `Edit` or `Write` holds each marker as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given the same fixture, when `Grep` or `Glob` runs in a child folder, or the same file is read twice, then no marker is attached after `Grep` and `Glob`, and one copy follows the repeated read. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/context/instruction-title-order-120x40.json`, when the recorded launches submit the prompt, then the session-naming request carries no instruction text and the order of the requests equals the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 The ledger row of R5 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards. The title order is observed at AS2.

## Scope

Owns: context/child-instructions.
Touches shared: none.
Out of scope: the tools themselves (F08).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/context.rs` and `apps/cli/tests/terminal_context.rs`.

## Open questions

None.
