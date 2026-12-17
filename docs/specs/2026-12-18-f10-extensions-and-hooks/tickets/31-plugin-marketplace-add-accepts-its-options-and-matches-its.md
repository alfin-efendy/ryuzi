---
id: f10-extensions-and-hooks/31
type: story
title: "plugin marketplace add accepts its options and matches its fixtures"
status: ready-for-agent
blocked_by: []
covers: [R55]
areas: [plugins/marketplace-add]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: plugin marketplace add accepts its options and matches its fixtures

## Outcome

`plugin marketplace add` accepts `--scope` and `--json`, compares all 18 cases of the schema fixture and writes the settings in the recorded key order. Demo path: add a directory marketplace with `--scope project` and read the settings.

## Why

`--scope` and `--json` are not accepted, the schema test compares four of 18 cases, and five fixtures are named by no test. Spec: f10-extensions-and-hooks R55.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `--scope` and `--json`, when `plugin marketplace add ./market` runs, then the output and the file it writes equal the recordings. Verify: a test at AS1 per option.
- [ ] AC2 Given the 18 cases of `tests/fixtures/extensions/plugin-marketplace-schema-print.json`, then each is compared by value. Verify: the schema test covers all 18.
- [ ] AC3 Given `tests/fixtures/extensions/plugin-marketplace-add-rewrites-print.json`, `tests/fixtures/extensions/plugin-marketplace-basic-refusals-print.json`, `tests/fixtures/extensions/plugin-marketplace-repeated-writes-print.json` and `tests/fixtures/extensions/plugin-settings-key-order-print.json`, then tests name and compare them. Verify: `cargo test` names all four.
- [ ] AC4 The ledger row of R55 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr, the exit status and the settings files.

## Scope

Owns: plugins/marketplace-add.
Touches shared: none.
Out of scope: Marketplaces from other sources (32).

## Open questions

None.
