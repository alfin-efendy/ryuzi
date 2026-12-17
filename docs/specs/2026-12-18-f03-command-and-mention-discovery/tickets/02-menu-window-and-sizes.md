---
id: f03-command-and-mention-discovery/02
type: story
title: "The command menu matches its recorded window, sizes and near misses"
status: ready-for-agent
blocked_by: []
covers: [R1, R2]
areas: [discovery/menu-window]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: The command menu matches its recorded window, sizes and near misses

## Outcome

The command menu's order, five-row window, description column and cuts equal the recordings at every recorded size. Demo path: open the menu at 120x40, 80x24, 70x24, 60x20 and 40x20 and compare each with its recording.

## Why

Rows R1 and R2 are partial: the near misses and the window recordings are not compared, and the narrow sizes are replayed with Ryuzi's own command list. Spec: f03-command-and-mention-discovery R1, R2.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/slash-near-miss-and-history-120x40.json`, when its steps are replayed, then the cells after each step equal the recording, near misses included. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/discovery/menu-window-and-long-names-120x40.json` and its 80x24 sibling, when replayed, then the window, the held column and the cut labels equal the recording. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC3 Given `tests/fixtures/discovery/descriptions-wide-120x40.json`, when replayed, then the descriptions wrapped or cut by cells equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 Given the steps of `tests/fixtures/discovery/menu-and-mention-list-70x24.json` and its 60x20 and 40x20 siblings, when replayed with the recorded command list, then the menu rows equal the recorded rows. Verify: a test at the terminal seam compares the fixtures.
- [ ] AC5 The ledger rows of R1 and R2 name the new tests as proof, and their gaps say only what waits for F10 (the 21 bundled prompt commands). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/menu-window.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: the bundled prompt commands (F10), the filter and its tie order (03).

## Hints (may be stale)

The comparing tests live in `apps/cli/tests/terminal_discovery.rs`; the menu window is `apps/cli/src/adapters/input/tui/menu.rs`.

## Open questions

None.
