---
id: f09-settings-and-policy/24
type: story
title: "/config opens the settings list and sets a setting by key"
status: ready-for-agent
blocked_by: []
covers: [R47]
areas: [settings/config-command]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: /config opens the settings list and sets a setting by key

## Outcome

`/config` opens the settings list with its search and toggles, and `/config key=value` (alias `/settings`) sets a setting by key, also in print mode. Demo path: run `/config` and `/config key=value` and compare each frame and file with the recording.

## Why

Ryuzi lists `/config` but does not run it, and has no `/config key=value`. Spec: f09-settings-and-policy R47.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `/config`, when the list opens and keys search and toggle, then each frame equals `tests/fixtures/settings/status-config-and-cost-120x40.json`. Verify: a test at the shell seam compares the fixture.
- [ ] AC2 Given `/config key=value` and `/settings key=value`, in the shell and in print mode, then the setting is written as the recording says. Verify: a test at each seam compares the fixture.
- [ ] AC3 The ledger row of R47 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Scope

Owns: settings/config-command.
Touches shared: none.
Out of scope: `/status` and `/cost` (F04).

## Open questions

None.
