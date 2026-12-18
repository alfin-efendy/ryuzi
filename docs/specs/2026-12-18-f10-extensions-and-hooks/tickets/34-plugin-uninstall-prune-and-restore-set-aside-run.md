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

`plugin uninstall`, `prune` and `restore-set-aside` remove a plugin, remove unused ones and restore the options that were set aside. Demo path: install a plugin, run `plugin uninstall` and read the cache, the install records and the settings.

## Why

Ryuzi answers the three forms as unsupported, and the fixture records the panel's remove flow only. Spec: f10-extensions-and-hooks R59.

## Interfaces

Consumes (exists at this ticket's base):
- `plugin install <plugin>` at the user and project scope, the plugin cache folders, `installed_plugins.json` and `enabledPlugins` (existing).
Produces (exact, because 32 builds on it):
- `plugin uninstall <plugin>` removes an installed plugin's cache copy, install record, enabled flag and saved options as the reference does

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin uninstall` (with `--scope`, `--keep-data`, `--prune`, `--yes` and `--json`), `plugin prune` (with `--scope`, `--dry-run` and `--yes`) and `plugin restore-set-aside` (with and without `--discard`) is recorded as a fixture beside the existing ones. The recording follows the probe harness: print mode, a fresh profile and workspace, every address on loopback, no file of the user's home read. The reference sets options aside when an organization's settings replace a marketplace of the same name, so the case that holds something set aside is recorded in the disposable container of product-parity D35 and ADR 0078, and the recording names the files that hold it. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an installed plugin, when `plugin uninstall` runs at each scope, then the cache copy, the data folder (kept with `--keep-data`), the `.orphaned_at` mark, the install record, the `enabledPlugins` entry, the saved options in `pluginConfigs`, stdout, stderr and the exit status equal the recording after the identity substitutions of ADR 0003, ADR 0004 and ADR 0046. Given `--json` with `--prune`, then the run is refused with `--json cannot be used with --prune`. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given plugins that the recording calls unused, then `plugin prune` lists them with `--dry-run`, removes them with `--yes`, and is refused without `--yes` when input or output is piped, as the recording shows. Verify: a test at AS1 per case.
- [ ] AC4 Given nothing set aside, then `plugin restore-set-aside <plugin>` prints `No options or secrets are set aside for <plugin>.` Given options set aside, then it restores them and `--discard` deletes them, with the lines the recording shows. Verify: a test per case at AS1.
- [ ] AC5 The ledger row of R59 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, and `index.md` is regenerated with `make docs-index`. While the storage of the secrets of sensitive options is undecided, the row stays `partial` and names the secrets in its gap (product-parity D37). Verify: read the row, then `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, the exit status and the plugin files.

## Scope

Owns: plugins/remove.
Touches shared: none.
Out of scope: The panel's remove flow (40). Removing the plugins of a removed marketplace (32 calls this ticket's uninstall). Reading `userConfig` (29), whose secrets of sensitive options wait for the owner's decision on where Ryuzi keeps them. `--cowork` (R71, deferred).

## Hints (may be stale)

- The reference's handlers are in `chunk-b5qwc574.js`: its text for nothing set aside is `No options or secrets are set aside for <plugin>.`

## Open questions

None.
