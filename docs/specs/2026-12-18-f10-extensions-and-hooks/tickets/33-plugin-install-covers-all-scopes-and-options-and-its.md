---
id: f10-extensions-and-hooks/33
type: story
title: "plugin install covers all scopes and options and its fixtures"
status: ready-for-agent
blocked_by: [32]
covers: [R58]
areas: [plugins/install]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: plugin install covers all scopes and options and its fixtures

## Outcome

`plugin install` installs at user, project and local scope with the recorded options, reads the cache variables and matches the entry refusals. Demo path: install a plugin at `--scope local` and read the cache folder and the local settings.

## Why

The local scope and the other options are refused, nothing records them or the cache variables, and six fixtures are named by no test. Spec: f10-extensions-and-hooks R58.

## Interfaces

Consumes (exists at this ticket's base):
- `plugin install <plugin>` at the user and project scope, the plugin cache folders and the install records (existing).
- `plugin marketplace add <source>` accepts each source kind of R56 and records the marketplace as the reference does (from 32). Installing with the option --marketplace <source> adds the marketplace first.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin install` at the local scope, with `--json`, `--yes`, `--accept-command`, `--replace` and `--marketplace`, and with the four cache variables is recorded as a fixture beside the existing ones. The recording follows the probe harness: print mode, a fresh profile and workspace, every address on loopback, no file of the user's home read, and git as product-parity D38 sets it. The case in which a marketplace-declared command really runs is recorded outside the command sandbox, as the hook-data fixture was. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--scope local`, when `plugin install` runs, then the cache folder, the install record with `scope` `local` and `projectPath`, the `enabledPlugins` entry in `.ryuzi/settings.local.json`, stdout, stderr and the exit status equal the recording after the identity substitutions of ADR 0003, ADR 0004 and ADR 0046. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `--json`, then stdout holds the one result line the recording shows, for a success and for a refusal. Given a marketplace entry that is installed by running a command, then without `--yes` or `--accept-command` the install is refused as the recording shows when stdin or stdout is not a terminal, `--yes` accepts the displayed command, and `--accept-command <sha256>` accepts only the command whose hash an earlier `--json` run reported. Verify: a test at AS1 per option.
- [ ] AC4 Given `--replace`, then a bare plugin name is refused as the recording shows. The switch between the vendor's own marketplaces has no counterpart, because Ryuzi installs no official marketplace (ADR 0046). Verify: a test at AS1.
- [ ] AC5 Given `--marketplace <source>` and plugin names, then the marketplace is added first in the user settings under the checks of `plugin marketplace add`, and each plugin is installed as the recording shows, for each source kind that 32 fetches. Verify: a test at AS1 per source kind.
- [ ] AC6 Given `RYUZI_PLUGIN_CACHE_DIR`, `RYUZI_PLUGIN_MCPB_DIR`, `RYUZI_PLUGIN_SEED_DIR` and `RYUZI_PLUGIN_USE_ZIP_CACHE`, which are the reference's `CLAUDE_CODE_PLUGIN_CACHE_DIR`, `CLAUDE_CODE_PLUGIN_MCPB_DIR`, `CLAUDE_CODE_PLUGIN_SEED_DIR` and `CLAUDE_CODE_PLUGIN_USE_ZIP_CACHE` under ADR 0004, then the cache folders and the form of the cached copy move or change as the recording shows. Verify: a test at AS1 per variable.
- [ ] AC7 Given the six cases of `tests/fixtures/extensions/plugin-install-entry-refusals-print.json`, then each is compared by value, including `entry-bad-name` and `entry-bare-with-root`. Verify: the entry test covers all six and fails when one is left out.
- [ ] AC8 Given `tests/fixtures/extensions/plugin-marketplace-install-versions-print.json`, `tests/fixtures/extensions/plugin-install-operands-print.json`, `tests/fixtures/extensions/plugin-cache-name-forms-print.json`, `tests/fixtures/extensions/plugin-marketplace-entry-paths-print.json` and `tests/fixtures/extensions/plugin-install-setting-values-print.json`, then a test loads each of the five and compares every case by value. Verify: `cargo test` runs those five tests green.
- [ ] AC9 The ledger row of R58 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, and `index.md` is regenerated with `make docs-index`. Verify: read the row, then `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr, the exit status and the cache and settings files.

## Scope

Owns: plugins/install.
Touches shared: the `plugin install` argument parser, which 29 also extends for `--config`.
Out of scope: `--config` and the `userConfig` it sets (29). Enabling, disabling and removing an installed plugin (34, 35). `--cowork` (R71, deferred). The vendor's official marketplace (R69, withdrawn).

## Hints (may be stale)

- `apps/cli/src/adapters/input/cli/plugin.rs` parses `install`, and `apps/cli/tests/plugins.rs` holds the neighbouring tests.

## Open questions

None.
