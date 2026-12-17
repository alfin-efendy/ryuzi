---
id: f03-command-and-mention-discovery/08
type: story
title: "The classic lists and the transcript under an open list match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R18, R19]
areas: [discovery/classic-lists]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: The classic lists and the transcript under an open list match their recordings

## Outcome

The classic renderer's list size and padding at the recorded sizes, its submissions, and the transcript rows hidden under an open list equal the recordings. Demo path: open the menu in the classic renderer at 70x24 and compare with `tests/fixtures/discovery/classic-list-size-70x24.json`.

## Why

Rows R18 and R19 are partial: six list-size recordings, the submissions launch and the transcript-under-list recording are not compared. Spec: f03-command-and-mention-discovery R18, R19.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/classic-list-size-70x24.json` and its five siblings, when replayed in the classic renderer, then the list size and padding equal the recordings. Verify: a test at the terminal seam compares the six fixtures.
- [ ] AC2 Given the submissions launch of `tests/fixtures/discovery/classic-renderer-panels-80x24.json`, when replayed, then the submissions equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/discovery/transcript-under-open-list-120x40.json`, when replayed, then the rows covered by the open list and the row above are hidden without moving the transcript, as recorded. Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 The ledger rows of R18 and R19 have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/classic-lists.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: the help panel keys (07).

## Hints (may be stale)

The row-count rule is in `apps/cli/src/adapters/input/tui/menu.rs`; the transcript cover is in `apps/cli/src/adapters/input/tui/view.rs`.

## Open questions

None.
