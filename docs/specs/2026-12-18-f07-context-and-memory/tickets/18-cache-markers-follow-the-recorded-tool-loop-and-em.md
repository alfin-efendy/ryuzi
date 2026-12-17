---
id: f07-context-and-memory/18
type: story
title: "Cache markers follow the recorded tool loop and empty records"
status: ready-for-agent
blocked_by: []
covers: [R28]
areas: [context/cache-markers]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: Cache markers follow the recorded tool loop and empty records

## Outcome

The message cache marker sits where the reference puts it in a tool loop and after an empty stream-json record (`(no content)`), and moves as the two recorded switches move it. Demo path: run a tool loop and read where the marker is.

## Why

Those markers are compared by no test. Spec: f07-context-and-memory R28.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/context/message-cache-marker-print.json`, when a tool loop runs, then the marker of each request is in the recorded block. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given the same fixture, when a stream-json record has empty content, then the block reads `(no content)` and carries the marker as recorded. Verify: the same test.
- [ ] AC3 Given the same fixture, when each of the two recorded switches is set, then the marker moves as recorded. Verify: the same test.
- [ ] AC4 The ledger row of R28 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/cache-markers.
Touches shared: none.
Out of scope: removing the markers (19).

## Hints (may be stale)

The existing test is `apps/cli/tests/context.rs::cache_markers_and_fork_history_survive_resume_fork_and_continue`.

## Open questions

None.
