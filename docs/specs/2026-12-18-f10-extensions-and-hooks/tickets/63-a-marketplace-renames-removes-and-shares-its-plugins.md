---
id: f10-extensions-and-hooks/63
type: story
title: "A marketplace renames, removes and shares its plugins"
status: ready-for-agent
blocked_by: []
covers: [R78]
areas: [plugins/marketplace-members]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 63: A marketplace renames, removes and shares its plugins

## Outcome

What a marketplace's owner writes into `marketplace.json` reaches the people who use it: a renamed plugin goes on under its new name, a withdrawn one is uninstalled when the owner asks for it, and a dependency may come from a marketplace that the owner names. Demo path: rename a plugin in a directory marketplace, start Ryuzi and read `enabledPlugins`.

## Why

Ryuzi checks the types of these members and does nothing with them. No row named them before. Spec: f10-extensions-and-hooks R78.

Static reading of the reference, which the recording confirms or corrects (chunk-w5hzhzjk.js, `NNt` and `x("settings")`):

- `renames` is a map from an old name to the current one, or to null when the plugin is gone. "The loader follows this on plugin-not-found and migrates user settings to the new name."
- `forceRemoveDeletedPlugins` true: plugins that the marketplace no longer lists "will be automatically uninstalled and flagged for users".
- `allowCrossMarketplaceDependenciesOn` names the marketplaces whose plugins may be installed as dependencies. "Only the root marketplace's allowlist applies".
- A settings file can hold a whole small marketplace: the source `settings` with a `name` and its `plugins`.

The changelog adds two rules. 2.1.345: a plugin must not be uninstalled "after a rename when their marketplace can't be read". 2.1.340: for third-party marketplaces "most edits to a plugin's marketplace listing now reach you only with a new version or a reinstall".

## Interfaces

Consumes (exists at this ticket's base):
- Marketplaces from every source, their refresh, and the install, uninstall and update of their plugins (existing).
- The saved options, the data folder and the enabled state of a plugin (existing).
Produces (exact, because 64 builds on it):
- `the move of an installed plugin to another id, with its enabled state, options and data`

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with git as product-parity D38 sets it, when a directory and a `file` git marketplace change, then the settings, the records, the cache, `system/init` and the output of `plugin list` are recorded for: a plugin renamed in `renames`; one renamed to null; a rename while the marketplace's file cannot be read or is not JSON; a plugin that is no longer listed, with `forceRemoveDeletedPlugins` true, false and absent; a dependency in the same marketplace, in one that `allowCrossMarketplaceDependenciesOn` names and in one it does not; an edit of an entry's `description`, `source` and `hooks` without a new version, then with one, then after a reinstall; and an inline marketplace of source `settings`. Verify: the new fixture tests/fixtures/extensions/plugin-marketplace-members-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given a plugin that `renames` moves, then the install record, `enabledPlugins` of every scope, the saved options and the data folder carry the new name as recorded, and the plugin loads. Verify: a test at AS1 compares the files.
- [ ] AC3 Given a marketplace whose file cannot be read or is broken, then no plugin of it is uninstalled, renamed or unloaded, and it goes on from its installed copy. Verify: a test at AS1 for both cases compares the records before and after.
- [ ] AC4 Given a plugin that is no longer listed, then it is uninstalled and told as recorded when `forceRemoveDeletedPlugins` is true, and stays otherwise. Verify: a test at AS1 for each value.
- [ ] AC5 Given a plugin with `dependencies`, when it is installed, then those of its own marketplace and of the allowed ones are installed with it, and another one is refused with the recorded words. Verify: a test at AS1 for each case.
- [ ] AC6 Given an edit of a marketplace entry without a new version, then an installed plugin changes only where the fixture shows it. Verify: a test at AS1 for each edited member.
- [ ] AC7 Given a marketplace of source `settings`, then its plugins can be installed and loaded as recorded. Verify: a test at AS1.
- [ ] AC8 The ledger row of R78 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec with marketplaces on disk, observed through the profile's files, `system/init` and stdout.

## Edge cases to pin

- A chain of renames ends at the last name, and a circle changes nothing.
- A plugin that the user enabled under both the old and the new name keeps the new one's value, as recorded.
- The names of plugins that managed settings redirect are 64's.

## Scope

Owns: plugins/marketplace-members.
Touches shared: the plugin loader and the install records.
Out of scope: managed `pluginRedirects` (64), the vendor's own marketplace (R69, withdrawn), and the other sources of a plugin entry (65, 66).

## Open questions

None.
