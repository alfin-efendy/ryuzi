---
id: f10-extensions-and-hooks/68
type: story
title: "A plugin's options reach its servers, hooks and skills, and its bundled server starts"
status: ready-for-agent
blocked_by: [29]
covers: [R49, R51]
areas: [plugins/options-use]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 68: A plugin's options reach its servers, hooks and skills, and its bundled server starts

## Outcome

What a user set with `plugin configure` is there for the plugin's tool servers, hooks and skills, and a tool server that a plugin ships as a bundle starts. Demo path: configure a plugin whose bundled server needs a key and call its tool.

## Why

Ticket 29 stores the options and leaves their use out, and no ticket held it. Ryuzi unpacks a plugin's `.mcpb` and `.dxt` bundles and starts no server of one. Spec: f10-extensions-and-hooks R49, R51.

Static reading of the reference, which the recording confirms or corrects (chunk-apeq4vjx.js):

- `${user_config.<option>}` is replaced in a plugin's tool server entries, in the `args` form of its hooks and in the body of its skills and commands. A hook also gets `CLAUDE_PLUGIN_OPTION_<KEY>` in its environment.
- In a hook's shell form the placeholder is refused: "The substituted value would be re-parsed by the shell. Use exec form instead".
- A server whose option is not set does not start and says so.

The changelog says for 2.1.349: "Fixed a plugin's `.mcpb` or `.dxt` MCP server failing to start when its manifest leaves out `args`". Ryuzi does not copy that fault.

## Interfaces

Consumes (exists at this ticket's base):
- The stored options of a plugin, plain and sensitive (from 29).
- The plugin's tool servers of `.mcp.json`, its hooks and its skills (existing).
- The bundles that an install unpacks (existing, `crates/ryuzi-engine/src/adapters/output/plugins/bundles.rs`).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a plugin with a plain option, a sensitive one and one that is not set uses them, then the started server's arguments and environment, the hook's arguments and environment, the skill's text, the notices and `system/init` are recorded for: `.mcp.json` with the placeholder in `args`, `env`, `url` and `headers`; a hook in the `args` form and in the shell form; a skill body; a bundle with a manifest that has `args`, one without, one with a `user_config` of its own, and one for another platform. Every sensitive value is synthetic. The hooks start a shell, so the runs are made outside the harness's sandbox, as that file says. Verify: the new fixture tests/fixtures/extensions/plugin-options-and-bundles-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the options, then a plugin's server starts with the values in the places of the fixture. Verify: a test at AS5 with the mock tool server reads its arguments and environment.
- [ ] AC3 Given the options, then a hook of the plugin gets them in its `args` and as `RYUZI_PLUGIN_OPTION_<KEY>` and `CLAUDE_PLUGIN_OPTION_<KEY>`, the second so that an existing plugin runs unchanged (ADR 0046, as amended 2027-01-01). Given the shell form with a placeholder, then the hook does not run and the recorded words say why. Verify: a test at AS5 for each.
- [ ] AC4 Given a skill or command body with the placeholder, then the plain value stands in its place, and a sensitive one is replaced as recorded. Verify: a test at AS5 reads the request.
- [ ] AC5 Given a plugin whose manifest names a `.mcpb` or a `.dxt`, then its server starts and its tools are offered under the recorded names, also when the bundle's manifest has no `args`. Verify: a test at AS5 for both endings and for the missing `args`.
- [ ] AC6 Given an option that is required and not set, then the server does not start and the recorded notice names the option and how to set it. Verify: a test at AS5.
- [ ] AC7 No sensitive value is in a log, a notice, `system/init`, `/mcp` or the output of `plugin list`. Verify: a test searches every output of AC2 to AC6 for the marker value.
- [ ] AC8 The ledger rows of R49 and R51 cite the new fixture and tests and lose these gaps. R58's row loses the unpacked bundle. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS5 of the root spec: versioned plugin folders in a temporary profile, observed through the mock server's log, the hook log and the requests.

## Edge cases to pin

- An option whose value holds `${...}` or a quote is put in as it is and not expanded again.
- `RYUZI_SKIP_PLUGIN_MCP_BUNDLES` (28) leaves the bundle's server out.
- A plugin that an untrusted workspace enables starts no server and runs no hook (ADR 0052).

## Scope

Owns: plugins/options-use.
Touches shared: the start of a plugin's tool servers (F11's client).
Out of scope: setting and storing the options (29), the other variables of a skill's body (58), and installing a bundle that is no plugin.

## Open questions

None.
