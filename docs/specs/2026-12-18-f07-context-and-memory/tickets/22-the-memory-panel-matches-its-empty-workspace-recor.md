---
id: f07-context-and-memory/22
type: story
title: "The Memory panel matches its empty-workspace recording"
status: ready-for-agent
blocked_by: []
covers: [R32]
areas: [memory/panel]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: The Memory panel matches its empty-workspace recording

## Outcome

`/memory` opens the Memory panel for an empty workspace as recorded. Demo path: open `/memory` in an empty folder and read the panel.

## Why

The empty-workspace panel is compared by no test. Spec: f07-context-and-memory R32.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/context/memory-panel-empty-120x40.json`, when `/memory` opens in the recorded empty workspace, then the panel equals the recording except for the rows that ADR 0055 omits. Verify: a test at the shell seam compares the fixture.
- [ ] AC2 The ledger row of R32 in `ledger.md` has the state `delivered` with the new test as proof and a gap that names only the auto-memory switch and the folder row, which ADR 0055 omits until 30 builds them. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent. The existing tests of the area stay as guards.

## Scope

Owns: memory/panel.
Touches shared: none.
Out of scope: the auto-memory switch and the folder row (30), and editing a file (29).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/terminal_compaction.rs`.

## Open questions

None.
