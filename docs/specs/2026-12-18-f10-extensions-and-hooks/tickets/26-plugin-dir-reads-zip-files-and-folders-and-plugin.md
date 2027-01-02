---
id: f10-extensions-and-hooks/26
type: story
title: "--plugin-dir reads zip files and folders and --plugin-url fetches one"
status: ready-for-agent
blocked_by: []
covers: [R46, R47]
areas: [plugins/session-options]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: --plugin-dir reads zip files and folders and --plugin-url fetches one

## Outcome

`--plugin-dir` (and `RYUZI_PLUGIN_DIRS`) loads a plugin folder, a folder of plugins or a `.zip`, `--plugin-dir-no-mcp` loads without tool servers, and `--plugin-url` fetches a `.zip` for one Session. Demo path: run a print turn with `--plugin-dir` on a `.zip` and read `system/init`.

## Why

A `.zip` and a folder of plugins are not read, `--plugin-dir-no-mcp` loads nothing, and nothing records `--plugin-url`. Spec: f10-extensions-and-hooks R46, R47. The reference's variable is `CLAUDE_CODE_PLUGIN_DIRS`. Ryuzi reads it as `RYUZI_PLUGIN_DIRS` and never reads `CLAUDE_*` (ADR 0004). A recording sets the reference's name and a Ryuzi test sets Ryuzi's name.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/extensions/plugin-dir-zip-and-url-print.json` holds `--plugin-dir` with zips and folders, `--plugin-dir-no-mcp`, `CLAUDE_CODE_PLUGIN_DIRS`, and `--plugin-url` with its refusals, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given a `.zip` and a folder of plugins as in the AC1 recording, then `system/init` lists each valid plugin as `<name>@inline` and reports each invalid one in its plugin errors. Verify: a test at AS1 compares the AC1 fixture.
- [ ] AC3 Given `tests/fixtures/extensions/enabled-plugins-inline-errors-print.json`, then a test names and compares it: the invalid manifests and missing folders that `--plugin-dir` names, in the workspace and outside it, and the `enabledPlugins` scope and key cases. Verify: a test at AS1 compares the fixture, and a search of `apps/cli/` and `crates/ryuzi-engine/` finds its name in a test source.
- [ ] AC4 Given `--plugin-dir-no-mcp` and `RYUZI_PLUGIN_DIRS`, then the plugin loads without its tool servers, from `.mcp.json` and from the manifest's `mcpServers` (case `no-mcp-manifest`), and a plugin named in the variable loads as the AC1 recording shows. Verify: a test at AS1.
- [ ] AC5 Given `--plugin-url` on a loopback address, then the `.zip` is fetched and loaded for the Session only, as the AC1 recording shows, and nothing is installed in the profile. The reference sends no header that names a product: its `User-Agent` is `Bun/1.5.0` (case `url-good`). Ryuzi's `User-Agent` names Ryuzi (ADR 0003, ADR 0017), and the rest of the request is compared. Given each refusal of the recording, then the plugin error equals it and the run goes on. Verify: a test at AS1 against a loopback server.
- [ ] AC6 The ledger rows of R46, R47 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Edge cases to pin

- A zip with one top folder is read from that folder. A zip with two top folders is one empty plugin with the file's name (case `zip-layouts`).
- A zip entry with `../` refuses the whole zip (case `zip-refusals`).
- The unpacked folder is under the temporary folder and is gone when the run ends.
- A folder of plugins loads each child that has a manifest, in name order, one level deep. Other children are skipped without an error. A child with a bad manifest is a plugin error (case `folders`).
- A folder with its own manifest or component folders is one plugin, and its children are not read (cases `folders`, `one-folder-kinds`).
- Two plugins with one name are both listed and both give their commands (case `dup-names`).
- The order is `--plugin-dir`, then the variable, then `--plugin-dir-no-mcp`, then `--plugin-url` (cases `env-dup`, `url-order`).
- The variable is split at `;` on Windows. Empty entries and outer spaces are dropped. A relative entry is ignored without an error. `~/` is expanded in the variable and not in `--plugin-dir` (cases `env-*`).
- One `--plugin-url` value can hold several URLs with white space between them. Redirects are followed, and a `file:` URL is read (cases `url-good`, `url-not-full`).
- A user and password in the URL are sent as Basic authorization. The error text holds neither them nor the query (case `url-http-errors`).
- A plugin error does not change the exit status. Text output and stderr say nothing (case `zip-refusals`).

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through `system/init` and a loopback server.

## Scope

Owns: plugins/session-options.
Touches shared: none.
Out of scope: The manifest (27) and the plugin's contributions (28). The recording uses only loopback addresses.

## Open questions

None.
