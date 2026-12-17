---
id: f10-extensions-and-hooks/27
type: story
title: "Plugin manifest members are read and compared"
status: ready-for-agent
blocked_by: []
covers: [R48, R52]
areas: [plugins/manifest]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: Plugin manifest members are read and compared

## Outcome

A plugin's manifest members `homepage`, `repository`, `license`, `keywords`, `metadata`, `dependencies`, `optionalDependencies`, `engines`, `defaultEnabled`, `network` and `experimental` are read as the reference reads them. Demo path: load a plugin whose `engines` refuses this version and read the plugin error.

## Why

The members after `author` are not compared, and nothing records the dependency and engine members. Spec: f10-extensions-and-hooks R48, R52.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the manifest members from `homepage` on and the members `dependencies`, `optionalDependencies`, `engines`, `defaultEnabled`, `network` and `experimental` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a manifest with each member of R48, then valid and invalid values give the recorded result and errors. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given `dependencies`, `optionalDependencies`, `engines`, `defaultEnabled` and `network`, then each decides what it needs enabled, which versions it runs on, whether it starts enabled and what it may reach as recorded. Verify: a test per member at AS5.
- [ ] AC4 The ledger rows of R48, R52 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: versioned plugin folders in a temporary profile.

## Scope

Owns: plugins/manifest.
Touches shared: none.
Out of scope: The components a manifest lists (28, 29).

## Open questions

None.
