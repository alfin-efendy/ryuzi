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

- [ ] AC1 The reference's behaviour for a `.zip` and for a folder of plugins given to `--plugin-dir`, for `--plugin-dir-no-mcp`, for `CLAUDE_CODE_PLUGIN_DIRS` (its separator and its order against `--plugin-dir`) and for `--plugin-url` is recorded as a fixture beside the existing ones. The recording is made through the stock harness under the rules of its `TASK-HEADER.md` (print mode, a loopback mock Provider, no sign-in). The `.zip` files are made by the harness's own script, and `--plugin-url` points at a loopback server that the script runs. Its refusals are recorded too: a text that is no full URL, an address that answers with an error, and a file that is no zip. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a `.zip` and a folder of plugins as in the AC1 recording, then `system/init` lists each valid plugin as `<name>@inline` and reports each invalid one in its plugin errors. Verify: a test at AS1 compares the AC1 fixture.
- [ ] AC3 Given `tests/fixtures/extensions/enabled-plugins-inline-errors-print.json`, then a test names and compares it: the invalid manifests and missing folders that `--plugin-dir` names, in the workspace and outside it, and the `enabledPlugins` scope and key cases. Verify: a test at AS1 compares the fixture, and a search of `apps/cli/` and `crates/ryuzi-engine/` finds its name in a test source.
- [ ] AC4 Given `--plugin-dir-no-mcp` and `RYUZI_PLUGIN_DIRS`, then the plugin loads without reading its `.mcp.json`, and a plugin named in the variable loads as the AC1 recording shows. Verify: a test at AS1.
- [ ] AC5 Given `--plugin-url` on a loopback address, then the `.zip` is fetched and loaded for the Session only, as the AC1 recording shows, and nothing is installed in the profile. The fetch's `User-Agent` and other identity headers name Ryuzi and not the reference (ADR 0003, ADR 0017), and the rest of the request is compared. Given each refusal of the recording, then the plugin error equals it and the run goes on. Verify: a test at AS1 against a loopback server.
- [ ] AC6 The ledger rows of R46, R47 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through `system/init` and a loopback server.

## Scope

Owns: plugins/session-options.
Touches shared: none.
Out of scope: The manifest (27) and the plugin's contributions (28). The recording uses only loopback addresses.

## Open questions

None.
