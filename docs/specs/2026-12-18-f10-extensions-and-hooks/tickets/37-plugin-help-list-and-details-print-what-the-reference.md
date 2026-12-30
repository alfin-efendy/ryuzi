---
id: f10-extensions-and-hooks/37
type: story
title: "plugin help, list and details print what the reference prints"
status: ready-for-agent
blocked_by: []
covers: [R62]
areas: [plugins/list-and-details]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: plugin help, list and details print what the reference prints

## Outcome

`plugin` prints its help, and `plugin list` and `plugin details` list the installed plugins and show one. Demo path: install a plugin, then run `plugin list` and `plugin details <name>`.

## Why

Nothing records the help, `plugin list` or `plugin details`, and Ryuzi answers the last two as unsupported. Spec: f10-extensions-and-hooks R62.

## Interfaces

Consumes (exists at this ticket's base):
- `plugin install <plugin>` at the user and project scope, `installed_plugins.json`, `enabledPlugins` and the `--plugin-dir` plugins listed in `system/init` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin` help, `plugin list` (with `--json`, `--available` and `--data-size`) and `plugin details <name>` is recorded as a fixture beside the existing ones. The recording follows the probe harness: print mode, a fresh profile and workspace, every address on loopback, no file of the user's home read. It includes a fresh profile with nothing installed and a plugin that is not found. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `plugin` and its alias `plugins`, then the help equals the recording with the product name, the profile path and the variable names substituted (ADR 0001, ADR 0003, ADR 0004). Verify: a test at AS1 compares the fixture for both spellings.
- [ ] AC3 Given installed plugins, then `plugin list` and `plugin list --json`, with `--data-size` and with `--available --json`, and `plugin details <name>` print what the recording shows for stdout, stderr and the exit status, after the same substitutions. A message about the vendor's directory marketplace has no counterpart (ADR 0046). Verify: a test per form at AS1.
- [ ] AC4 Given `plugin list --available` without `--json` (the reference's help says it requires `--json`), or `plugin details` with a name that is installed nowhere, then stderr and the exit status equal the recording. Verify: a test at AS1 per case.
- [ ] AC5 The ledger row of R62 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, and `index.md` is regenerated with `make docs-index`. While Ryuzi's built-in plugins are undecided, the row stays `partial` and names `--locked-off` and any built-in plugin row in its gap (product-parity D37). Verify: read the row, then `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr and the exit status.

## Scope

Owns: plugins/list-and-details.
Touches shared: none.
Out of scope: The other `plugin` forms (29 to 36, 38, 39). The hidden `--locked-off` option and any row of the reference's built-in plugins, until the owner decides which built-in plugins Ryuzi offers (ADR 0046 leaves it open). `--cowork` (R71, deferred).

## Hints (may be stale)

- `apps/cli/tests/plugins.rs::the_plugin_forms_say_why_they_change_nothing` pins the current `unsupported invocation` answers.

## Open questions

None.
