---
id: f10-extensions-and-hooks/36
type: story
title: "plugin update updates an installed plugin"
status: ready-for-agent
blocked_by: []
covers: [R61]
areas: [plugins/update]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: plugin update updates an installed plugin

## Outcome

`plugin update` updates an installed plugin to its marketplace's version. Demo path: raise the version in a directory marketplace, run `plugin update` and read the cache.

## Why

Nothing records `plugin update`, and Ryuzi answers it as unsupported. Spec: f10-extensions-and-hooks R61.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin update` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an installed plugin and a newer version in its marketplace, when `plugin update` runs, then the cache, the records and the output equal the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC3 The ledger row of R61 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, the exit status and the plugin files.

## Scope

Owns: plugins/update.
Touches shared: none.
Out of scope: Automatic updates (32).

## Open questions

None.
