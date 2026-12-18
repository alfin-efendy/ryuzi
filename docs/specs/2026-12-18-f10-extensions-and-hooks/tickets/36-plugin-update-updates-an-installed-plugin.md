---
id: f10-extensions-and-hooks/36
type: story
title: "plugin update updates an installed plugin"
status: ready-for-agent
blocked_by: []
covers: [R61]
areas: [plugins/update]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: plugin update updates an installed plugin

## Outcome

`plugin update` updates an installed plugin to its marketplace's version. Demo path: raise the version in a directory marketplace, run `plugin update`, and read the cache and `installed_plugins.json`.

## Why

Nothing records `plugin update`, and Ryuzi answers it as unsupported. The install message already tells the user to run it when the marketplace holds a newer version. Spec: f10-extensions-and-hooks R61.

## Interfaces

Consumes (exists at this ticket's base):
- `plugin install <plugin>` for a directory marketplace at the user and project scope, the plugin cache folders and the install records, including the message that names `ryuzi plugin update` (existing). A record at the local scope is seeded from the recording in the tests.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin update` (with a plugin name, `--scope`, `--yes`, `--accept-command` and `--json`) is recorded as a fixture beside the existing ones. The recording follows the probe harness: print mode, a fresh profile and workspace, every address on loopback, no file of the user's home read. It includes a plugin that is already current, a plugin that is not installed, and the run without `--scope`, where the reference detects the scope. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an installed plugin and a newer version in its directory marketplace, when `plugin update` runs, then the cache folders (the new version and the old one), the install records, stdout, stderr and the exit status equal the recording after the identity substitutions of ADR 0003, ADR 0004 and ADR 0046. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given a plugin that is current, a plugin that is not installed, an unknown `--scope`, and `--json`, then stdout, stderr and the exit status equal the recording of each case. Verify: a test at AS1 per case.
- [ ] AC4 Given a marketplace entry that is installed by running a command, then `plugin update` refuses to run a changed command without `--yes` or `--accept-command <sha256>` when stdin or stdout is not a terminal, as the recording shows. Verify: a test at AS1.
- [ ] AC5 The ledger row of R61 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, and `index.md` is regenerated with `make docs-index`. Verify: read the row, then `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, the exit status and the plugin files.

## Scope

Owns: plugins/update.
Touches shared: none.
Out of scope: Automatic updates and `FORCE_AUTOUPDATE_PLUGINS` (32). Marketplace refresh with `plugin marketplace update` (32). `--cowork` (R71, deferred).

## Hints (may be stale)

- `tests/fixtures/extensions/plugin-marketplace-install-versions-print.json`, case `version-change-notice`, records the install message that names `plugin update`.

## Open questions

None.
