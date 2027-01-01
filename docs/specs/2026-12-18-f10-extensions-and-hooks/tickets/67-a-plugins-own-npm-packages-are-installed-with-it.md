---
id: f10-extensions-and-hooks/67
type: story
title: "A plugin's own npm packages are installed with it"
status: ready-for-agent
blocked_by: []
covers: [R58]
areas: [plugins/packages]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 67: A plugin's own npm packages are installed with it

## Outcome

A plugin with a `package.json` and a lockfile gets its packages into its copy, and an update that cannot get them leaves the working version in use. Demo path: install a plugin whose tool server needs one package and start a session.

## Why

Ryuzi copies a plugin's folder and installs nothing into it, so a tool server or hook that needs a package fails at its first start. Spec: f10-extensions-and-hooks R58.

Static reading of the reference, which the recording confirms or corrects (chunk-19h2agpx.js):

- It installs only what a lockfile fixes: `package-lock.json` or `npm-shrinkwrap.json` of lockfile version 2 or 3, or a text `bun.lock`. A yarn or pnpm lockfile is not supported, and packages come from the registry only.
- When it cannot, the plugin stays and the reason is told: `Skipped installing this plugin's dependencies: <reason>.`

The changelog says for 2.1.348: "Fixed automatic plugin updates replacing a working plugin with one whose npm packages couldn't be installed". Ryuzi does not copy that fault.

## Interfaces

Consumes (exists at this ticket's base):
- `plugin install` and the automatic pass, which copy a plugin into the cache and then change its record (existing).
- The runner that starts a program so that it asks nobody (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when plugins with a `package.json` are installed from a marketplace on disk with a registry on loopback, then the command it runs, the files of the copy, the records, stdout, stderr and the exit status are recorded for: lockfile versions 1, 2 and 3; a text `bun.lock`; a yarn lockfile; no lockfile; `overrides`; a package with an install script; one that comes from a git address; a registry that does not answer; no npm; a folder that brings its own `node_modules`; and an automatic update to a version whose packages cannot be installed. Verify: the new fixture tests/fixtures/extensions/plugin-npm-packages-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given a plugin with a supported lockfile, when it is installed, then its copy holds the packages of the fixture, and no script of a package ran. Verify: a test at AS1 with the loopback registry compares the tree.
- [ ] AC3 Given each unsupported case, then the plugin is installed without packages and the recorded reason is told, also in `--json`. Verify: a test at AS1 for each case.
- [ ] AC4 Given an update, by hand or automatic, whose packages cannot be installed, then the record still names the old copy and the plugin goes on working. Verify: a test at AS1 compares the record and runs the plugin's hook.
- [ ] AC5 Given a plugin that is loaded from a folder of the user's own marketplace, then nothing is installed into that folder, unless the fixture shows it. Verify: a test at AS1 compares the folder before and after.
- [ ] AC6 The ledger row of R58 cites the new fixture and tests and loses a plugin's packages from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec with a loopback registry, observed through the profile's files and stdout.

## Edge cases to pin

- An interrupted install leaves no half copy that a session would load.
- The marketplace's folder is never used as the working folder of npm, so that its `.npmrc` cannot change the registry unless the fixture shows it.

## Scope

Owns: plugins/packages.
Touches shared: the copy of a plugin into the cache.
Out of scope: a plugin that is itself an npm package (66), and the plugins that a plugin depends on (27, 63).

## Open questions

None.
