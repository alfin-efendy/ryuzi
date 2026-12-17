---
id: f04-provider-access-and-models/25
type: story
title: "/usage shows the recorded cost lines and the Stats tab"
status: ready-for-agent
blocked_by: []
covers: [R41]
areas: [usage/cost-and-stats]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: /usage shows the recorded cost lines and the Stats tab

## Outcome

`/usage`, `/cost` and `/stats` show the Session's cost lines, plan usage and the Stats tab as recorded. Demo path: run a prompt, open `/usage`, and compare the cells with the fixture.

## Why

Row R41 is partial: `tests/fixtures/settings/status-config-and-cost-120x40.json` records the cost lines and the Stats tab, which Ryuzi does not show. Spec: f04-provider-access-and-models R41.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because another ticket builds on it):
- The cost lines of the Usage tab, as `tests/fixtures/settings/status-config-and-cost-120x40.json` records them

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/settings/status-config-and-cost-120x40.json`, when replayed, then the cost lines and the Stats tab equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given an Anthropic Model and an OpenAI Model in one Session, then each Provider's cost is shown under its own name. Verify: a test at the terminal seam with the mock Provider.
- [ ] AC3 The ledger row of R41 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent.

## Scope

Owns: usage/cost-and-stats.
Touches shared: `apps/cli/src/adapters/input/tui/tests/status.rs` (new cases).
Out of scope: the subscription quota (R52, 28) and the other tabs of the Settings panel (F09).

## Open questions

None.
