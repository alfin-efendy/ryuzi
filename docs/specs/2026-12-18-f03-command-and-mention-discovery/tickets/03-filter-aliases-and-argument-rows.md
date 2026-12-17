---
id: f03-command-and-mention-discovery/03
type: story
title: "The filter, aliases and argument rows match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R3, R4, R5]
areas: [discovery/filter-and-completion]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The filter, aliases and argument rows match their recordings

## Outcome

Filtering after `/`, the tie order, the no-match row, aliases and the argument rows of `/config`, `/mcp`, `/model`, `/plugin` and `/tui` equal the recordings. Demo path: type `/qui`, `/he` and `/mcp ` in the menu and compare each with its recording.

## Why

Rows R3, R4 and R5 are partial: their tie order, unled filters, argument rows and alias fixtures are not compared. Spec: f03-command-and-mention-discovery R3, R4, R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/argument-hints-and-tie-order-120x40.json` and `tests/fixtures/discovery/filter-tie-order-classic-120x40.json`, when replayed, then the order of tied matches equals the recording. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC2 Given `tests/fixtures/discovery/no-match-row-and-unled-filters-120x40.json`, when replayed, then the no-match row and every unled filter equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/discovery/argument-rows-and-hidden-commands-120x40.json`, when replayed, then the argument rows of `/config`, `/mcp`, `/model`, `/plugin` and `/tui` equal the recording, and Down, Up and Tab walk and write them. Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 Given `tests/fixtures/discovery/alias-tab-capitals-and-wide-notices-120x40.json` and its classic twin, when replayed, then the alias rows, Tab and the history line equal the recordings. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC5 The ledger rows of R3, R4 and R5 have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/filter-and-completion.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: what each command does when it runs (the family of its subject), the menu window (02).

## Hints (may be stale)

The ranking is `crates/ryuzi-engine/src/domain/command.rs` and `crates/ryuzi-engine/src/domain/fuzzy.rs`.

## Open questions

None.
