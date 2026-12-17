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

`--plugin-dir` (and `CLAUDE_CODE_PLUGIN_DIRS`) loads a plugin folder, a folder of plugins or a `.zip`, `--plugin-dir-no-mcp` loads without tool servers, and `--plugin-url` fetches a `.zip` for one Session. Demo path: run a print turn with `--plugin-dir` on a `.zip` and read `system/init`.

## Why

A `.zip` and a folder of plugins are not read, `--plugin-dir-no-mcp` loads nothing, and nothing records `--plugin-url`. Spec: f10-extensions-and-hooks R46, R47.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `--plugin-url` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a `.zip` and a folder of plugins, then `system/init` lists each valid plugin as `<name>@inline` and reports each invalid one in its plugin errors. Verify: a test at AS1 compares `tests/fixtures/extensions/enabled-plugins-inline-errors-print.json`.
- [ ] AC3 Given `--plugin-dir-no-mcp` and `CLAUDE_CODE_PLUGIN_DIRS`, then the plugin loads without its tool servers and from the variable. Verify: a test at AS1.
- [ ] AC4 Given `--plugin-url` on a loopback address, then the `.zip` is fetched and loaded for the Session as recorded. Verify: a test at AS1 against a loopback server.
- [ ] AC5 The ledger rows of R46, R47 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through `system/init` and a loopback server.

## Scope

Owns: plugins/session-options.
Touches shared: none.
Out of scope: The manifest (27) and the plugin's contributions (28). The recording uses only loopback addresses.

## Open questions

None.
