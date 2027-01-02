---
id: f10-extensions-and-hooks/35
type: story
title: "plugin enable and plugin disable switch an installed plugin"
status: ready-for-agent
blocked_by: []
covers: [R60]
areas: [plugins/enable-disable]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: plugin enable and plugin disable switch an installed plugin

## Outcome

`plugin enable` and `plugin disable` turn an installed plugin on or off at a scope, and `plugin disable --all` turns every enabled plugin off. Demo path: install a plugin, run `plugin disable`, and read `enabledPlugins` in the settings.

## Why

Ryuzi answers both forms as unsupported, and the fixture records the panel's flows only. Spec: f10-extensions-and-hooks R60.

## Interfaces

Consumes (exists at this ticket's base):
- `enabledPlugins` in the user, project and local settings files, and the install records that `plugin install` writes for the user and project scope (existing). A record at the local scope is seeded from the recording in the tests.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/extensions/plugin-enable-disable-print.json` holds `plugin enable` and `plugin disable` with each scope and without, `--json`, `--all`, refusals and dependencies, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given an installed plugin, when `plugin enable` and `plugin disable` run with each of `--scope user`, `--scope project` and `--scope local` and without `--scope`, then `enabledPlugins` in the matching settings file, stdout, stderr and the exit status equal the recording after the identity substitutions of ADR 0003, ADR 0004 and ADR 0046. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `--json`, then stdout holds the one result line the recording shows. Verify: a test at AS1 per form.
- [ ] AC4 Given `plugin disable --all`, then every enabled plugin is turned off (cases `disable-all`, `disable-all-unrecorded`). The reference's `(6 default built-in plugins stay on)` and `builtinsLeftOn` have no counterpart in Ryuzi, which has no built-in plugins. Given `--all` with a plugin name, `--all` with `--scope`, or neither a name nor `--all`, then the run is refused with `--all can't be used with a plugin name`, `Cannot use --scope with --all` or `Please specify a plugin name or use --all to disable all plugins`, as the recording shows for stderr and the exit status. Verify: a test at AS1 per case.
- [ ] AC5 The ledger row of R60 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, and `index.md` is regenerated with `make docs-index`. Verify: read the row, then `make docs-check` prints no failure for the family folder.

## Edge cases to pin

- Without `--scope` the most local install is taken: local, then project, then user. A local entry for a user-installed plugin also makes local the detected scope (cases `all-scopes-installed`, `user-override-then-detect`).
- A `--scope` that is more local than the install writes an override there. A less local one is refused and names the installed scope (cases `project-scopes`, `local-scopes`).
- A plugin that is in the asked state already is a refusal with exit 1. The text names the scope only when `--scope` was given.
- A refused scope word and a missing name print no JSON, also with `--json` (case `refusals`).
- `enable` of an id that is not installed, or that no marketplace offers, writes `true` and succeeds. `disable` of it says that it is already disabled (case `refusals`).
- A bare name and another letter case of the id are accepted (case `bare-name`).
- `disable` of a plugin that an enabled plugin depends on is refused. `enable` turns its dependencies on too. `--all` ignores dependencies (case `dependencies`).
- A settings file that does not parse is not changed. Only a `--scope` that writes it reports it (cases `broken-settings`, `broken-user-settings`).
- The install records and the plugin files do not change.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, the exit status and the settings files.

## Scope

Owns: plugins/enable-disable.
Touches shared: none.
Out of scope: The panel's flows (40). `--cowork` (R71, deferred).

## Hints (may be stale)

- The three refusal texts of AC4 are in the reference's `chunk-b5qwc574.js`, in its `plugin disable` handler.

## Open questions

None.
