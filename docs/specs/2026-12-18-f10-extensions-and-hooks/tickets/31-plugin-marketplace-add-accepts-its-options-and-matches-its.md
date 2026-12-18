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

`plugin marketplace add` accepts `--scope`, `--json` and the two hidden options `--from-link` and `--resolve-only`, compares all 18 cases of the schema fixture and writes the settings in the recorded key order. Demo path: add a directory marketplace with `--scope project` and read the project settings.

## Why

`--scope` and `--json` are not accepted, nothing records them, the schema test compares four of 18 cases, and five fixtures are named by no test. Spec: f10-extensions-and-hooks R55.

## Interfaces

Consumes (exists at this ticket's base):
- `plugin marketplace add <directory>` with the schema refusals, `known_marketplaces.json` and `extraKnownMarketplaces` in the user settings (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin marketplace add` with `--scope user`, `--scope project`, `--scope local`, `--json`, `--from-link` and `--resolve-only` is recorded as a fixture beside the existing ones. The recording follows the probe harness: print mode, a fresh profile and workspace, every address on loopback, no file of the user's home read, and git as product-parity D38 sets it. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--scope` with `user`, `project` or `local`, when `plugin marketplace add ./market` runs, then `extraKnownMarketplaces` is written to the user settings, to the project's `.ryuzi/settings.json` or to its `.ryuzi/settings.local.json`, and stdout, stderr and the exit status equal the recording after ADR 0003's identity substitution. Verify: a test at AS1 per scope compares the fixture.
- [ ] AC3 Given `--json`, then the last line of stdout is the machine-readable result line the recording shows. Given `--from-link` and `--resolve-only`, then stdout holds the one JSON line the recording shows for each case. Verify: a test at AS1 per option.
- [ ] AC4 Given the 18 cases of `tests/fixtures/extensions/plugin-marketplace-schema-print.json`, then each is compared by value. Verify: the schema test covers all 18 and fails when one case is left out.
- [ ] AC5 Given `tests/fixtures/extensions/plugin-marketplace-add-rewrites-print.json`, `tests/fixtures/extensions/plugin-marketplace-basic-refusals-print.json`, `tests/fixtures/extensions/plugin-marketplace-repeated-writes-print.json` and `tests/fixtures/extensions/plugin-settings-key-order-print.json`, then a test loads each of the four and compares every case by value. Verify: `cargo test` runs those four tests green.
- [ ] AC6 The ledger row of R55 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, and `index.md` is regenerated with `make docs-index`. Verify: read the row, then `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr, the exit status and the settings files. A fixture's comparator names are mapped to Ryuzi's (ADR 0004, ADR 0005, ADR 0046).

## Scope

Owns: plugins/marketplace-add.
Touches shared: none.
Out of scope: Marketplaces from other sources and `--sparse` (32). `--claudeai` (R70, deferred). `--cowork` (R71, deferred). The vendor's official marketplace (R69, withdrawn).

## Hints (may be stale)

- `apps/cli/src/adapters/input/cli/plugin.rs` parses the `plugin` forms. `apps/cli/tests/plugins.rs` and `apps/cli/tests/common/plugin.rs` hold the neighbouring tests and the name mapping.

## Open questions

None.
