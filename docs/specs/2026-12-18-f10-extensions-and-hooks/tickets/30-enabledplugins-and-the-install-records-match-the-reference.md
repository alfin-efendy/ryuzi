---
id: f10-extensions-and-hooks/30
type: story
title: "enabledPlugins and the install records match the reference"
status: ready-for-agent
blocked_by: []
covers: [R54]
areas: [plugins/enabled-and-records]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: enabledPlugins and the install records match the reference

## Outcome

A print run that loads a plugin through `enabledPlugins` writes `plugins/installed_plugins.json` as the reference writes it. Demo path: put a cached user install in a profile, enable it in the local settings, run `-p`, and read `installed_plugins.json`.

## Why

The records of `tests/fixtures/extensions/enabled-plugins-installed-records-print.json` are not written, and the fixture is named by no test. Spec: f10-extensions-and-hooks R54.

## Interfaces

Consumes (exists at this ticket's base):
- `enabledPlugins` read from the user, project and local settings files, and a plugin loaded from `--plugin-dir` as `<name>@inline` (existing).
- `plugins/installed_plugins.json` as `plugin install` writes it for the user and project scopes (existing).
- The trust rule of ADR 0052 for a workspace's own settings (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a `--plugin-dir` folder whose manifest is `c10-plugin` version `1.0.0`, and `"c10-plugin@inline": true` in `enabledPlugins` of the user, the project or the local settings, when `-p` runs, then `plugins/installed_plugins.json` is created as the empty version 2 file: 35 bytes, 2-space indent, `version` before `plugins`, `plugins` an empty object and no final newline. With no such setting the file is not created. Verify: a test at AS1 loads the fixture and compares its cases `inline-enable-user`, `inline-enable-project`, `inline-enable-local` and `inline-enable-none`.
- [ ] AC2 Given a directory marketplace `c10-market`, a cached user install of `c10-plugin` version `1.0.0` and its user record, and `"c10-plugin@c10-market": true` in the local settings, when `-p` runs, then the file keeps the user record and gains a record with the members `scope` `local`, `installPath`, `version`, `installedAt`, `lastUpdated` and `projectPath` (the workspace), in that order. Without that setting the file is unchanged. Verify: a test at AS1 compares the cases `local-enable-local` and `local-enable-control`.
- [ ] AC3 Given the same cache in a workspace that is not trusted, then a project record with `scope` `project` is added only when the user settings and the project settings both set the plugin `true`. With the project setting alone the file is unchanged. In both cases the profile's global state file is unchanged. Verify: a test at AS1 compares the cases `untrusted-project-user-on` and `untrusted-project-user-off` (ADR 0052).
- [ ] AC4 Given an install record of scope `managed` and a settings file that enables the plugin at another scope, when `-p` runs, then the record takes that scope, as the case `load-managed` of `tests/fixtures/extensions/plugin-install-edges-print.json` records. Verify: a test at AS1 compares that case.
- [ ] AC5 The ledger row of R54 in `ledger.md` cites the new tests and loses the records from its gap. It keeps the fetch at start until 61 is done, and `index.md` is regenerated with `make docs-index`. Verify: read the row, then `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with a fresh profile, observed through the plugin records. The fixture's comparator names are mapped to Ryuzi's (`.claude-plugin` to `.ryuzi-plugin`, `.claude.json` to `.ryuzi.json`, `.claude/settings.json` to `.ryuzi/settings.json`) as ADR 0004, ADR 0005 and ADR 0046 say.

## Scope

Owns: plugins/enabled-and-records.
Touches shared: none.
Out of scope: The install command (33), and an enabled plugin that is not on the computer (61).

## Hints (may be stale)

- `apps/cli/tests/plugins.rs` holds the neighbouring tests, and `apps/cli/tests/common/plugin.rs` (`ryuzi_names`) maps the fixture's names.

## Open questions

None.
