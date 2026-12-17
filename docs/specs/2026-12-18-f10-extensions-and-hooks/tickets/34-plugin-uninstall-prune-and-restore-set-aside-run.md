---
id: f10-extensions-and-hooks/34
type: story
title: "plugin uninstall, prune and restore-set-aside run"
status: ready-for-agent
blocked_by: []
covers: [R59]
areas: [plugins/remove]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: plugin uninstall, prune and restore-set-aside run

## Outcome

`plugin uninstall`, `prune` and `restore-set-aside` remove a plugin, remove unused ones and restore what an update set aside. Demo path: install a plugin, run `plugin uninstall` and read the cache and settings.

## Why

Ryuzi answers the three forms as unsupported, and the fixture records the panel's remove flow only. Spec: f10-extensions-and-hooks R59.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin uninstall`, `prune` and `restore-set-aside` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an installed plugin, when `plugin uninstall` runs, then the files and records change as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given unused plugins and a set-aside copy, then `prune` and `restore-set-aside` act as recorded. Verify: a test per form at AS1.
- [ ] AC4 The ledger row of R59 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, the exit status and the plugin files.

## Scope

Owns: plugins/remove.
Touches shared: none.
Out of scope: The panel's remove flow (40).

## Open questions

None.
