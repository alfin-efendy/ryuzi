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

A plugin installed from a marketplace lists its commands and skills as `(<plugin>) <description>` among the prompt commands, and its agents in the @ list. A plugin switched off through `enabledPlugins` lists nothing. Demo path: install a plugin and compare the menu with `tests/fixtures/discovery/plugin-contributions-120x40.json`.

## Why

Row R15 is partial: only a plugin given by directory is tested. Spec: f03-command-and-mention-discovery R15; the disabled-plugin criterion (AC2) follows R11.

## Interfaces

Consumes (exists at this ticket's base):
- The CLI forms `plugin marketplace add <dir>` and `plugin install <plugin>@<marketplace>` (existing; `apps/cli/tests/plugins.rs` tests them). Ryuzi has no `plugin disable` form yet, and this ticket does not need it.
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/plugin-contributions-120x40.json`, when its steps are replayed after `plugin marketplace add` of a directory marketplace and `plugin install probe-plugin@probe-market`, then the menu rows for `/probe`, `/hello` (with Tab) and the @ list rows for `@plugin` equal the recording: `/probe-plugin:hello` and `/probe-plugin:plugin-skill` as `(probe-plugin) <description>`, and `* probe-plugin:plugin-agent (agent)`. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given the plugin of AC1 and `{"enabledPlugins": {"probe-plugin@probe-market": false}}` in the user settings, when the menu is opened with `/probe` and the @ list with `@plugin`, then none of the plugin's commands, skills or agents is listed (no `/probe-plugin:hello` or `/probe-plugin:plugin-skill` entry, and no `probe-plugin:plugin-agent (agent)` row). The comparator's print mode does not load such a plugin (`tests/fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json`, case `enabledPlugins false for the --plugin-dir plugin`); its interactive menu for it is not recorded. Verify: a test at the terminal seam.
- [ ] AC3 The ledger row of R15 names the new tests as proof, and its gap says only what waits for f10-extensions-and-hooks/25 and the tickets after it (the plugin entries' place among the bundled prompt commands that Ryuzi does not ship yet). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

Names: the recorded plugin has the manifest `.claude-plugin/plugin.json`. Ryuzi's test writes it as `.ryuzi-plugin/plugin.json`, and Ryuzi reads `.claude-plugin/` only when `.ryuzi-plugin/` lacks the file (ADR 0046). The profile's `plugins/` records and the settings keys `enabledPlugins` and `extraKnownMarketplaces` keep the recorded names (ADR 0046).

What a replay cannot compare, by decision:
- The bundled prompt commands that Ryuzi does not ship: `/claude-api` for good (ADR 0109), and the others until f10-extensions-and-hooks/25 and the tickets after it have built them. The test takes the set from Ryuzi's own command table, so that a command that ships later joins the comparison by itself. The replay leaves their entries out. `/debug`, `/batch`, `/loop` and `/deep-research`, which Ryuzi ships, stay in it and are compared by name, hint and place. Their descriptions are not compared: the fixtures hold them as `{bundledSkillDescription '/name'}`, because ADR 0025 makes bundled prompt text Ryuzi's own.
- The `/connect` entry (F04), and the footer row, which is Ryuzi's default mode footer because Ryuzi has no auto mode (ADR 0025; `tests/fixtures/authorization/mode-cycle-no-auto-120x40.json`).
- The vendor's own marketplace, which Ryuzi never installs or contacts (ADR 0046).

## Scope

Owns: discovery/plugin-contributions.
Touches shared: the test harness of `apps/cli/tests/terminal_plugins.rs` (new cases).
Out of scope: installing plugins and the marketplace (F10), running a plugin command, and plugin hooks and servers.

## Hints (may be stale)

The existing test is `apps/cli/tests/terminal_plugins.rs::plugin_dir_commands_and_skills_in_the_menu`; the plugin CLI tests are `apps/cli/tests/plugins.rs` (`marketplace_add_and_install_write_the_plugin_records`).

## Open questions

None.
