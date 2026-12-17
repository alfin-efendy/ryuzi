---
id: f03-command-and-mention-discovery/09
type: story
title: "The @ list's rows and agent entries match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R20, R25]
areas: [discovery/mention-list]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: The @ list's rows and agent entries match their recordings

## Outcome

The @ list shows files and agents with the recorded description columns, and agents in the recorded order, project winning a clash. Demo path: type `@` and `@al` in a git folder and compare with the recorded lists of `apps/cli/tests/terminal_discovery.rs`, such as `tests/fixtures/discovery/mention-list-80x24.json`.

## Why

Rows R20 and R25 are partial: the recorded lists are compared without the built-in agent rows, the plugin agents and the 60-cell cut, and a test depends on the letters of its test root. Spec: f03-command-and-mention-discovery R20, R25.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the recorded @ lists of `apps/cli/tests/terminal_discovery.rs`, when replayed in a test root with any letters, then the rows equal the recordings. Verify: a test at the terminal seam, run with two differently named test roots.
- [ ] AC2 Given `tests/fixtures/discovery/descriptions-wide-120x40.json`, when replayed, then the agent descriptions are cut to 60 cells as recorded. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given the recorded lists with the built-in and plugin agent rows, when Ryuzi lists the agents, then the rows equal the recordings once F12 supplies the built-in agents. Verify: a test at the terminal seam compares the fixture; until then the test names the missing rows.
- [ ] AC4 The ledger rows of R20 and R25 name the new tests as proof, and their gaps say only what waits for F12. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/mention-list.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: the built-in agents (F12), tool server resources (14).

## Hints (may be stale)

The merge of paths and agents is `crates/ryuzi-engine/src/domain/mention.rs`.

## Open questions

None.
