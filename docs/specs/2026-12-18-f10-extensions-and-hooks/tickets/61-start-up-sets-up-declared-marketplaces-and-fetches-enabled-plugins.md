---
id: f10-extensions-and-hooks/61
type: story
title: "Start-up sets up declared marketplaces and fetches the user's enabled plugins"
status: ready-for-agent
blocked_by: []
covers: [R54, R55]
areas: [plugins/startup-fetch]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 61: Start-up sets up declared marketplaces and fetches the user's enabled plugins

## Outcome

On a computer where only the settings file was copied, the marketplaces it declares and the plugins it enables are there after the first start. Demo path: put `extraKnownMarketplaces` and `enabledPlugins` in the user settings of an empty profile, run `-p` and read `system/init`.

## Why

Ryuzi loads a plugin only when `installed_plugins.json` or a seed folder has it, and sets up no marketplace that the settings declare. The reference does both at start, and the changelog says since 2.1.347 and 2.1.349 for whom. Spec: f10-extensions-and-hooks R54, R55.

- 2.1.347: "Fixed plugins in your own `enabledPlugins` settings not loading when they weren't on your computer yet".
- 2.1.349: interactive sessions "stop loading uninstalled plugins from a project's `enabledPlugins` when its `extraKnownMarketplaces` are set up. Install them, or run `/reload-plugins`".
- 2.1.349: start-up stops "downloading a plugin from your own `enabledPlugins` when only the project declares its marketplace or the project sets custom environment variables".

So the user's own settings fetch, and in the shell a project's files alone do not. The recording shows what a print run does with them.

## Interfaces

Consumes (exists at this ticket's base):
- `plugin marketplace add` and `plugin install` with their fetch, their records and their refusals (existing).
- The reading of `enabledPlugins` and `extraKnownMarketplaces` in each settings file, with the trust rule of ADR 0052 (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode and in the shell, with git as product-parity D38 sets it, when an empty profile starts with a marketplace that the user's file declares (a folder and a `file` git address) and a plugin of it that `enabledPlugins` of the user's, the project's or the local file turns on, then the records, the cache, `system/init`, the rows and the waiting time are recorded. Further cases: a marketplace that only the project declares; a project file with `env`; an untrusted workspace; a source that cannot be reached; a second program that starts at the same moment; and `/reload-plugins` after a start that left a project's plugin out. Verify: the new fixtures tests/fixtures/extensions/plugin-startup-fetch-print.json and tests/fixtures/extensions/plugin-startup-fetch-120x40.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given `extraKnownMarketplaces` in the user settings, when Ryuzi starts, then each marketplace that is not recorded yet is fetched and recorded as the fixture shows. Verify: a test at AS1 for both source kinds compares the records.
- [ ] AC3 Given a plugin that the user's own settings enable and that is not on the computer, then it is fetched, recorded and loaded in the same start or in the next, as recorded, in print mode and in the shell. Verify: a test at AS1 and one at AS2 compare the fixtures.
- [ ] AC4 Given a plugin that only the project's or the local file enables, or whose marketplace only the project declares, or a project that sets `env`, then the shell fetches nothing and the notice of the fixture names the command that installs it. A print run does what the fixture shows for each case. Verify: a test at AS2 and one at AS1 for each case read the log of the source.
- [ ] AC5 Given a source that cannot be reached, then the start goes on within the recorded time without the plugin, and the error is listed as recorded. Verify: a test at AS1 with a source that never answers.
- [ ] AC6 Given two programs that start at the same moment, then the plugin is fetched once and both records stay whole. Verify: a test at AS1 starts two and compares the files.
- [ ] AC7 The ledger rows of R54 and R55 cite the new fixtures and tests and lose the fetch at start from their gaps. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with an empty profile and marketplaces on disk, observed through the profile's files and `system/init`. AS2 on conhost for the shell.

## Edge cases to pin

- `RYUZI_DISABLE_NONESSENTIAL_TRAFFIC` and safe mode: the recorded case decides the first, and safe mode fetches nothing (F09).
- A plugin whose marketplace entry runs a command is not fetched at start, because nobody accepted the command (33).
- A marketplace that managed settings forbid is not set up (41).

## Scope

Owns: plugins/startup-fetch.
Touches shared: the plugin loader, which also reads seed folders.
Out of scope: the records of an enabled plugin that is installed (30), updates of installed plugins (62), and plugins synced from a web account (44).

## Open questions

None.
