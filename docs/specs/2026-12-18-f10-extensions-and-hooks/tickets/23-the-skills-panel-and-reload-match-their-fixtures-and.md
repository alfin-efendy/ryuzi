---
id: f10-extensions-and-hooks/23
type: story
title: "The skills panel and reload match their fixtures and skillOverrides"
status: ready-for-agent
blocked_by: []
covers: [R39, R40]
areas: [skills/panel-and-reload]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: The skills panel and reload match their fixtures and skillOverrides

## Outcome

`/skills` changes a skill's state through `skillOverrides` (`on`, `name-only`, `user-invocable-only`, `off`), and the reload and empty panel match their fixtures. Demo path: open `/skills`, set a skill to `off` and read the settings file.

## Why

`skillOverrides` is not read, and two fixtures are named by no test. Spec: f10-extensions-and-hooks R39, R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/extensions/skills-panel-empty-120x40.json` and `tests/fixtures/extensions/skill-command-added-while-running-120x40.json`, then tests name and compare them. Verify: `cargo test` names both fixtures.
- [ ] AC2 Given a state changed in the panel, then `skillOverrides` records it and the Skill tool and the menu follow it. Verify: a test at AS2 and a settings file check.
- [ ] AC3 The ledger rows of R39, R40 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 on conhost, as the root spec defines it.

## Scope

Owns: skills/panel-and-reload.
Touches shared: none.
Out of scope: The hidden `edit-skill-overrides` subcommand (44).

## Open questions

None.
