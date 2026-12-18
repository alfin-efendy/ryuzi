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
Produces (exact, because 29 and 30 build on it):
- The Memory panel lists a `User instructions` row and a `Project instructions` row even when neither file exists, as the recording shows.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/context/memory-panel-empty-120x40.json`, when `/memory` opens in the recorded empty workspace, then the panel step of the fixture holds on screen with three lines removed: the `Auto-memory  on` row and the `Open auto-memory folder` row, which 30 adds (ADR 0077), and the documentation link, which ADR 0055 still omits (spec D14). The test takes the recorded rows 28 to 39 in order, removes those three lines (rows 31, 35 and 37), and expects the remaining nine rows at the bottom of the screen, rows 31 to 39. The two file rows read `User instructions` with `Saved in ~/profile/AGENTS.md` and `Project instructions` with `Saved in ./AGENTS.md`, because the recorded `CLAUDE.md` names take the file names of ADR 0026 and the profile folder of ADR 0004. The header rows 1 to 3 are not compared. Verify: a test at the shell seam compares the fixture's first step; its second step, the `Opened` lines after Enter, belongs to 29.
- [ ] AC2 The ledger row of R32 in `ledger.md` stays `partial`, adds the new test to its proof, names only the `Auto-memory` row and the `Open auto-memory folder` row as its gap, and names ticket 30, which builds them, in its ticket cell. Verify: `make docs-check` prints no failure for the family folder's ledger.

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
