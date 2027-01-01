---
id: f10-extensions-and-hooks/70
type: story
title: "The Discover view of the plugin panel installs a plugin"
status: ready-for-agent
blocked_by: [40]
covers: [R66]
areas: [plugins/discover-view]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 70: The Discover view of the plugin panel installs a plugin

## Outcome

`/plugin` lists the plugins of the added marketplaces, shows one with its parts and its warning, and installs it at the scope the user picks. `/plugin install <name>@<marketplace>` installs without the screens. Demo path: add a directory marketplace, open `/plugin`, pick a plugin and install it for the project.

## Why

Ryuzi's panel is read-only: its keys switch the tabs, the Discover tab is empty, and `/plugin` with a word after it does nothing. Spec: f10-extensions-and-hooks R66.

Static reading of the reference, which the recording confirms or corrects (chunk-ze0wt04w.js, `CBt`; chunk-z1mp3hbr.js): `/plugin install` (or `i`) takes nothing, a marketplace, a plugin, `<plugin>@<marketplace>`, or `<plugin> --marketplace <source>`, and `/plugin help` prints a list of the commands.

The changelog changed two things since the recording of 2.1.337:

- 2.1.339: "`/plugin install <name>@<marketplace>` to install at user scope right away when you type it, instead of opening the details screen".
- 2.1.353: "Fixed holding Enter after `/plugin` ... accidentally installing plugins".

## Interfaces

Consumes (exists at this ticket's base):
- The reload of the running Session's plugins with its report line (from 40).
- `plugin install` with its scopes, its question about a command and its refusals (existing).
- The panel with its five tabs, its frame and its footer (existing).
Produces (exact, because 24, 71 and 72 build on it):
- `the list, details and notice screens of the plugin panel, with search, focus and the keys of a row`

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in the shell at 120x40 with a directory marketplace of three plugins, then the screens, the files and the transcript rows are recorded for: `/plugin` on the Discover tab, a search with `/`, the details of a plugin, an install at each of the three scopes, `Not now`, a plugin that is installed already and one that runs a command; each form of `/plugin install`, a usage error and `/plugin help`; no git; no marketplace; and Enter held for two seconds after `/plugin`. Verify: the new fixture tests/fixtures/extensions/plugin-panel-discover-120x40.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given `/plugin`, then the Discover tab lists the plugins, filters them by the search and shows the details with the recorded rows. The rows about the vendor's directory have no counterpart (ADR 0046), and the product's name is Ryuzi's (ADR 0003). Verify: a test at AS2 compares each screen.
- [ ] AC3 Given a scope in the details, then the settings, the records and the cache equal those of `plugin install` at that scope, and the transcript has the recorded row. Verify: a test at AS2 for each scope reads the files.
- [ ] AC4 Given `/plugin install <name>@<marketplace>`, then the plugin is installed at user scope at once, with the recorded row and no screen. Given the other forms, then each opens or answers as recorded. Verify: a test at AS2 for each form.
- [ ] AC5 Given a plugin whose entry runs a command, then the command is shown and runs only after a yes. Verify: a test at AS2 with no answer, a no and a yes.
- [ ] AC6 Given Enter held after `/plugin`, then the panel opens and nothing is installed. Verify: a test at AS2 sends the repeated key and compares the profile's files.
- [ ] AC7 Given `/plugin help`, then the list of the commands is printed with Ryuzi's name and without the vendor's directory. Verify: a test at AS2 compares the rows.
- [ ] AC8 The ledger row of R66 cites the new fixture and tests and loses the Discover tab and the install from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 on conhost, as the root spec defines it, with a marketplace on disk, observed through the screen and the profile's files.

## Edge cases to pin

- A plugin that fails to install leaves the panel open with the recorded error.
- Managed settings that forbid a marketplace hide its plugins as 41 builds it.
- The panel reads nothing from the network to open.

## Scope

Owns: plugins/discover-view.
Touches shared: the panel `apps/cli/src/adapters/input/tui/plugin_panel.rs` and the `/plugin` row of the composer.
Out of scope: the Installed tab (71), the Marketplaces tab (72), `/skill-doctor` and its tab (24), `/plugin validate` (38) and `/plugin tag` (39).

## Hints (may be stale)

`apps/cli/src/adapters/input/tui/composer/enter_run_menu.rs` runs `/plugin` only without an argument. The older recording `tests/fixtures/extensions/plugin-marketplace-install-remove-120x40.json` holds the details screen and the three scopes.

## Open questions

None.
