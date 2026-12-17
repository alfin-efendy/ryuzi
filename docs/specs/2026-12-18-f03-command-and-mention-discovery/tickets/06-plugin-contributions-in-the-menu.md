---
id: f03-command-and-mention-discovery/06
type: story
title: "A marketplace plugin's commands, skills and agents are listed as recorded"
status: ready-for-agent
blocked_by: []
covers: [R15]
areas: [discovery/plugin-contributions]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: A marketplace plugin's commands, skills and agents are listed as recorded

## Outcome

A plugin installed from a marketplace lists its commands and skills as `(<plugin>) <description>` among the bundled prompt commands, and its agents in the @ list. Demo path: install a plugin and compare the menu with `tests/fixtures/discovery/plugin-contributions-120x40.json`.

## Why

Row R15 is partial: only a plugin given by directory is tested. Spec: f03-command-and-mention-discovery R15; the disabled-plugin criterion (AC2) comes from R11.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/plugin-contributions-120x40.json`, when its steps are replayed with a plugin installed from a marketplace, then the menu rows and the @ list equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given the plugin is disabled, then its commands and agents are no longer listed. Verify: a test at the terminal seam.
- [ ] AC3 The ledger row of R15 has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/plugin-contributions.
Touches shared: the test harness of `apps/cli/tests/terminal_plugins.rs` (new cases).
Out of scope: installing plugins and the marketplace (F10).

## Hints (may be stale)

The existing test is `apps/cli/tests/terminal_plugins.rs::plugin_dir_commands_and_skills_in_the_menu`.

## Open questions

None.
