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

Static reading of the reference (chunk-w5hzhzjk.js, `NNt` and `x("settings")`), which the recording of 2.1.358 confirms with the limits that the criteria below name:

- `renames` is a map from an old name to the current one, or to null when the plugin is gone. "The loader follows this on plugin-not-found and migrates user settings to the new name."
- `forceRemoveDeletedPlugins` true: plugins that the marketplace no longer lists "will be automatically uninstalled and flagged for users".
- `allowCrossMarketplaceDependenciesOn` names the marketplaces whose plugins may be installed as dependencies. "Only the root marketplace's allowlist applies".
- A settings file can hold a whole small marketplace: the source `settings` with a `name` and its `plugins`.

The changelog adds two rules. 2.1.345: a plugin must not be uninstalled "after a rename when their marketplace can't be read". 2.1.340: for third-party marketplaces "most edits to a plugin's marketplace listing now reach you only with a new version or a reinstall". The recording shows this for a git marketplace. A directory marketplace takes up edited hooks and source at the next start (cases d-edit-hooks, d-edit-source, g-edit-hooks, g-edit-source).

## Interfaces

Consumes (exists at this ticket's base):
- Marketplaces from every source, their refresh, and the install, uninstall and update of their plugins (existing).
- The saved options, the data folder and the enabled state of a plugin (existing).
Produces (exact, because 64 builds on it):
- `the move of an installed plugin to another id, with its enabled state, options and data`

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/extensions/plugin-marketplace-members-print.json and tests/fixtures/extensions/plugin-marketplace-members-120x40.json hold the renames, the broken files, the removals, the dependencies, the edited entries and the settings marketplace, from 2.1.358. Verify: the fixtures exist and name the build, and `make docs-check` accepts them.
- [ ] AC2 Given a plugin that `renames` moves, then the install record, `enabledPlugins` of every scope and the saved options carry the new name as recorded, and the plugin loads in the same start. The data folder is not moved: the old one stays with its files, and the new name gets an empty one (cases u-rename, u-rename-data). A git marketplace needs `marketplace update` first (case u-rename-git). Verify: a test at AS1 compares the files.
- [ ] AC3 Given a marketplace whose file cannot be read or is broken, then no plugin of it is uninstalled or renamed and no setting changes, and its plugins do not load: `plugin list` says `Marketplace <name> failed to load: cache-miss` (cases d-badjson, d-missing, g-badjson-copy, g-missing-copy). A git marketplace whose update fails keeps its installed copy, and its plugins load (case g-badjson-update). Verify: a test at AS1 for both cases compares the records before and after.
- [ ] AC4 Given a plugin that is no longer listed, then it is uninstalled at the next start when `forceRemoveDeletedPlugins` is true: no row says so, and `/plugin` lists it under `Needs attention` as `removed` (cases u-unlisted-true, t-unlisted-true-detail). Otherwise it stays, with `Plugin <name> not found in marketplace <marketplace>` (case u-unlisted-false). Its saved options are removed and its data folder stays, in the shell and in print mode (D24). Verify: a test at AS1 for each value.
- [ ] AC5 Given a plugin with `dependencies`, when it is installed, then those of its own marketplace and of the allowed ones are installed with it (cases dep-same, dep-allowed). Another one is not installed: the install succeeds without a word about it, and the plugin then fails to load with `Dependency "<id>" is not installed — run ...` (case dep-denied). Only the list of the root plugin's marketplace counts (cases dep-root-only, dep-root-names-far). Verify: a test at AS1 for each case.
- [ ] AC6 Given an edit of a marketplace entry without a new version, then an installed plugin changes only where the fixture shows it: `plugin details` shows a new description at once, and a git marketplace keeps the hooks and the source until a new version or a reinstall, which `plugin update` says (cases g-edit-hooks, g-reinstall-hooks). Verify: a test at AS1 for each edited member.
- [ ] AC7 Given a marketplace of source `settings`, then its plugins can be installed and loaded once a shell start or a `-p` run has added the marketplace (cases set-print, set-sync, t-inline). Before that, `plugin install` refuses with the recorded words (case set-url). A plugin of it cannot have a relative source (case set-relative-sync). Verify: a test at AS1.
- [ ] AC8 The ledger row of R78 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec with marketplaces on disk, observed through the profile's files, `system/init` and stdout.

## Edge cases to pin

- A chain of renames ends at the last name, and a circle changes nothing. A chain that ends at a name that is not listed changes nothing either (cases u-chain, d-circle, d-chain).
- A plugin that the user enabled under both the old and the new name keeps the new one's value. With the old one `true` and the new one `false`, the record of the old one goes and nothing is installed. With the old one `false`, nothing changes (cases d-both-new-false, d-both-old-false).
- A disabled plugin is not moved to its new name (case u-rename-disabled).
- A rename is not followed while the old name is still listed (case d-rename-only-map).
- `renames` to null removes the `enabledPlugins` entries and the saved options, and keeps the install record, which `plugin list` shows as disabled (cases u-null, d-null).
- A force-removed plugin that a project's settings still enable keeps a local install record (case d-unlisted-true).
- The reference's shell also deletes the data folder of a force-removed plugin (case t-unlisted-true), and its print mode keeps it. Its print mode removes the saved options in some runs only (case u-unlisted-true, `repeats`). Ryuzi does not copy either: D24 says what it does.
- The shell keeps the removed plugins in `plugins/flagged-plugins.json` with `flaggedAt` and `seenAt`. Its detail shows `Reason: delisted` and `Dismiss` (case t-unlisted-true-detail).
- The names of plugins that managed settings redirect are 64's.

## Scope

Owns: plugins/marketplace-members.
Touches shared: the plugin loader and the install records.
Out of scope: managed `pluginRedirects` (64), the vendor's own marketplace (R69, withdrawn), and the other sources of a plugin entry (65, 66).

## Open questions

None.
