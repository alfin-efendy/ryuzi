---
id: f10-extensions-and-hooks/35
type: story
title: "plugin enable and plugin disable switch an installed plugin"
status: ready-for-agent
blocked_by: []
covers: [R60]
areas: [plugins/enable-disable]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: plugin enable and plugin disable switch an installed plugin

## Outcome

`plugin enable` and `plugin disable` turn an installed plugin on or off at a scope. Demo path: disable a plugin and read `enabledPlugins`.

## Why

Ryuzi answers both forms as unsupported, and the fixture records the panel's flows only. Spec: f10-extensions-and-hooks R60.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin enable` and `plugin disable` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an installed plugin, when `plugin enable` and `plugin disable` run at each scope, then `enabledPlugins` and the output change as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 The ledger row of R60 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, the exit status and the settings files.

## Scope

Owns: plugins/enable-disable.
Touches shared: none.
Out of scope: The panel's flows (40).

## Open questions

None.
