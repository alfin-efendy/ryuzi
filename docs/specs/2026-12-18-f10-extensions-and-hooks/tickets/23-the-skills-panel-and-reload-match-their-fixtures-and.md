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

`/skills` changes a skill's state through `skillOverrides` (`on`, `name-only`, `user-invocable-only`, `off`), and the reload and empty panel match their fixtures. Demo path: open `/skills`, set a skill to `name-only` and read the workspace's local settings file.

## Why

`skillOverrides` is not read, and two fixtures are named by no test. The recorded panel changes one skill to `name-only` and writes `.claude/settings.local.json`, but its coverage says that the effect on requests, the other states, and the save location and persistence were not tested. Spec: f10-extensions-and-hooks R39, R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `skillOverrides` is recorded as a fixture beside the existing ones: the keys that move a skill through the four states in the panel, the file each change is saved in and whether it persists after a restart, and the effect of each state on the Skill tool's listing in a request and on the slash menu. The recording is made through the stock harness under the rules of its `TASK-HEADER.md`, in print mode and in a terminal on conhost, against a loopback mock Provider with no sign-in. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `tests/fixtures/extensions/skills-panel-empty-120x40.json` and `tests/fixtures/extensions/skill-command-added-while-running-120x40.json`, then a test names and compares each of them. Verify: `cargo test` passes and a search of `apps/cli/` and `crates/ryuzi-engine/` finds both fixture names in test sources.
- [ ] AC3 Given a skill whose state is changed in the panel, then the workspace's `.ryuzi/settings.local.json` holds `skillOverrides` with the skill's name and its state, as the recorded `.claude/settings.local.json` does (ADR 0005), and the panel shows the notice and the state label that the recording shows. Verify: a test at AS2 compares the fixtures `skills-panel-120x40.json` and the AC1 one, and a check of the settings file's bytes.
- [ ] AC4 Given each state, then the Skill tool and the menu follow the reference's schema text (chunk-w5hzhzjk.js): `on` (the value when the key is absent) lists the skill with its description, `name-only` lists it without its description, `user-invocable-only` hides it from the Model and keeps `/<name>`, and `off` hides it from both. Verify: a test per state at AS1 on the Skill tool's listing in the first request, and at AS2 on the slash menu.
- [ ] AC5 The ledger rows of R39, R40 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 on conhost, as the root spec defines it, and AS1 for the requests.

## Scope

Owns: skills/panel-and-reload.
Touches shared: none.
Out of scope: The hidden `edit-skill-overrides` subcommand (44), and the panel's search with `/` and sort with `t`, which the spec's R40 does not list.

## Open questions

None.
