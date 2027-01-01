---
id: f10-extensions-and-hooks/28
type: story
title: "Plugins contribute agents, themes, monitors and other components"
status: ready-for-agent
blocked_by: []
covers: [R49, R50]
areas: [plugins/components]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Plugins contribute agents, themes, monitors and other components

## Outcome

The `RYUZI_SKIP_PLUGIN_*` variables skip the plugin tool servers they name, and the manifest's `themes`, `lspServers`, `monitors`, `channels`, `settings` and `types` are read. Demo path: set `RYUZI_SKIP_PLUGIN_MCP_SERVERS`, load a plugin whose `.mcp.json` declares a server and read that no server of the plugin starts.

## Why

The skip variables are not read, and nothing records the other components. Spec: f10-extensions-and-hooks R49, R50. The reference has four skip variables, all about a plugin's tool servers (chunk-apeq4vjx.js): `CLAUDE_CODE_SKIP_PLUGIN_MCP_SERVERS` skips every plugin's tool servers, `CLAUDE_CODE_SKIP_PLUGIN_MCP_SERVERS_EXCEPT` lists plugins (a bare name or `name@marketplace`, comma-separated) that it does not skip, and `CLAUDE_CODE_SKIP_PLUGIN_LOCAL_MCP_SERVERS` and `CLAUDE_CODE_SKIP_PLUGIN_MCP_BUNDLES` skip two parts of them. Ryuzi reads them as `RYUZI_SKIP_PLUGIN_MCP_SERVERS`, `RYUZI_SKIP_PLUGIN_MCP_SERVERS_EXCEPT`, `RYUZI_SKIP_PLUGIN_LOCAL_MCP_SERVERS` and `RYUZI_SKIP_PLUGIN_MCP_BUNDLES`, and never reads `CLAUDE_*` (ADR 0004). A recording sets the reference's name and a Ryuzi test sets Ryuzi's name.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The plugin reader already reads a plugin's `.mcp.json` (`crates/ryuzi-engine/src/adapters/output/plugins.rs`), and ADR 0070 offers the Monitor tool to print mode.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the four skip variables and for a plugin's `themes`, `lspServers`, `monitors`, `channels`, `settings` and `types` is recorded as a fixture beside the existing ones, in `--plugin-dir` runs. The recording is made through the stock harness under the rules of its `TASK-HEADER.md` (print mode, a loopback mock Provider, no sign-in). A case that starts a plugin's tool server or monitor script starts a process of the reference, and is run outside the command sandbox, as that file says for cases in which the reference starts a shell. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each of the four `RYUZI_SKIP_PLUGIN_*` variables, then the plugin tool servers it names are not started and not offered, and the plugin's other contributions load as before. Verify: a test per variable at AS5 compares the AC1 fixture.
- [ ] AC3 Given a valid value of each of `themes`, `lspServers`, `monitors`, `channels`, `settings` and `types`, then the plugin loads with no plugin error. Given an invalid value of each, then `system/init` reports the recorded plugin error and the plugin contributes nothing. The reference's messages include `types must name a TypeScript declaration file ending in '.d.ts'` and `types must stay inside the plugin directory (no '..' segment)` (chunk-w5hzhzjk.js), and a channel names a server that must be a key of the plugin's `mcpServers`. Verify: a test per member at AS5 compares the AC1 fixture.
- [ ] AC4 Given `settings` with a key on the reference's allowlist and one that is not, then, while the plugin is enabled, the first is merged into the user settings and the second is not, as the AC1 recording shows. Verify: a test at AS5 compares the fixture.
- [ ] AC5 Given `monitors`, then the plugin's monitors are armed as persistent Monitor tasks as the AC1 recording shows (ADR 0070): one whose `when` is `always` or absent at the start and on a reload, and one with `on-skill-invoke:<skill>` the first time that this skill is used (chunk-w5hzhzjk.js, "Arm trigger"). Verify: a test at AS5 compares the fixture.
- [ ] AC6 The ledger rows of R49, R50 in `ledger.md` no longer name the skip variables or the components above in their gaps. A row has the state `delivered` only when no gap remains: R49's gap also names the manifest's own paths (60) and the use of a plugin's options and bundles (68), and R50's names any component whose reader is another family's ticket. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: versioned plugin folders in a temporary profile.

## Scope

Owns: plugins/components.
Touches shared: the plugin reader (`crates/ryuzi-engine/src/adapters/output/plugins.rs`), one member each.
Out of scope: Starting a language server and the LSP tool (f08-actions-and-tools/12), reading a custom theme file (f02-terminal-interaction/18), the tool servers themselves (F11), the manifest's paths for commands, agents, skills and hooks (60), a plugin's agents (43) and its Stop handlers (02).

## Open questions

None.
