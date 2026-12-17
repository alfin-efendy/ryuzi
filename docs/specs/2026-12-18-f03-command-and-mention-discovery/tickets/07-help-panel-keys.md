---
id: f03-command-and-mention-discovery/07
type: story
title: "The help panel's keys and tabs match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R17]
areas: [discovery/help-panel]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: The help panel's keys and tabs match their recordings

## Outcome

The help panel moves between its tabs with Left and Right and wraps, takes Down and typed letters in its lists, and closes as recorded in both renderers. Demo path: open `/help`, press Left, Down and type letters, and compare with the recordings.

## Why

Row R17 is partial: Left, the wrap, Down and typed letters, and Right from Custom commands in the classic renderer are not built. Spec: f03-command-and-mention-discovery R17.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/help-tabs-left-wrap-120x40.json`, when replayed, then Left and the wrap between the tabs equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/discovery/help-list-down-focus-120x40.json`, when replayed, then Down moves the focus into a list as recorded. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/discovery/help-list-typed-keys-120x40.json`, when replayed, then typed letters in the lists equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 Given `tests/fixtures/discovery/classic-help-custom-right-120x40.json`, when replayed in the classic renderer, then Right from Custom commands equals the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC5 The ledger row of R17 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/help-panel.
Touches shared: the key handling of the help panel (`apps/cli/src/adapters/input/tui/tests/help.rs` and its widget).
Out of scope: the keybinding actions of the selectors (F02).

## Hints (may be stale)

The panel's tests are in `apps/cli/src/adapters/input/tui/tests/help.rs`.

## Open questions

None.
