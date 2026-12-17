---
id: f10-extensions-and-hooks/30
type: story
title: "enabledPlugins and the install records match the reference"
status: ready-for-agent
blocked_by: []
covers: [R54]
areas: [plugins/enabled-and-records]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: enabledPlugins and the install records match the reference

## Outcome

The records of `installed_plugins.json` for an inline or locally enabled plugin are written as the reference writes them. Demo path: enable a local plugin and read `installed_plugins.json`.

## Why

The records of `tests/fixtures/extensions/enabled-plugins-installed-records-print.json` are not written, and the fixture is named by no test. Spec: f10-extensions-and-hooks R54.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/extensions/enabled-plugins-installed-records-print.json`, then Ryuzi writes the same records for an inline and a locally enabled plugin. Verify: a test at AS1 names and compares that fixture.
- [ ] AC2 The ledger row of R54 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with a fresh profile, observed through the plugin records.

## Scope

Owns: plugins/enabled-and-records.
Touches shared: none.
Out of scope: The install command (33).

## Open questions

None.
