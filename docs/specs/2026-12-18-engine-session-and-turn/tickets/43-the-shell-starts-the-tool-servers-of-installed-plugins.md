---
id: engine-session-and-turn/43
type: story
title: "The shell starts the tool servers of installed plugins"
status: ready-for-agent
blocked_by: [42]
covers: [R14, SC1, SC2, SC4, R21, R22]
areas: [engine/session-assembly, shell/launch]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: The shell starts the tool servers of installed plugins

## Outcome

When a plugin that the launch loads declares a tool server in its `.mcp.json`, the shell starts it in the background with its other tool servers, as print mode does, provided the comparator's shell does the same. The launch input that kept plugin tool servers out of the shell is gone.

"Plugin tool servers" in this ticket are the servers that `plugins::mcp_servers` returns today: those of a plugin loaded from a `--plugin-dir` option (`Source::Inline`), when `--strict-mcp-config` is not given. Print mode starts these and no others. It skips every plugin from a marketplace (`Source::Market`), so "as print mode does" cannot mean those. The servers of marketplace plugins are not changed here (see Scope).

Demo path: launch the shell with `--plugin-dir` on a plugin whose `.mcp.json` declares one stdio server, against the mock Provider. Wait for the startup, then send a prompt. The `/mcp` panel lists the server, and the request lists its tool, as the fixture of AC1 records.

## Why

The first drift of the spec's table: print mode starts plugin tool servers and the shell never does. Spec: engine-session-and-turn R14, SC1, SC2, SC4, R21, R22; D9, D14, D36.

## Interfaces

Consumes (exists at this ticket's base):
- With a background start, the Session gives the client a startup to poll, and one Session step for the client to call when the startup completes (from 36)
- Both clients open their Session through the assembly and drive every Turn through the Session handle (from 42)
Produces (exact, because 44 and 48 build on it):
- The assembly starts the tool servers of installed plugins for both clients; the launch input for plugin tool servers no longer exists.

## Acceptance criteria

- [ ] AC1 Given the comparator, when this ticket starts, then its behaviour is recorded before any code changes, by the procedure of the epic's Binding constraints: the reference build's shell, driven with `tools/conpty-capture`, launched with `--plugin-dir` on one plugin whose `.mcp.json` declares one stdio server, and `tools/mock-provider` as the Provider. The print-mode recording of the same plugin shape is `tests/fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json`. The new record is a fixture under `tests/fixtures/extensions/<name>.json` that holds the `/mcp` panel's screen after the startup and the first request's list of tools. The comparator's own prose in the request is recorded by placeholder and length, not copied (ADR 0025, ADR 0011). Verify: the fixture is in the first commit of the pull request, before any code change.
- [ ] AC2 Given a plugin from `--plugin-dir` that declares a tool server, when the shell's startup completes, then the server is started and its tool is listed in the next request, as the fixture records. The test's `.mcp.json` names the plugin's root as `${RYUZI_PLUGIN_ROOT}` where the recording has the comparator's `${CLAUDE_PLUGIN_ROOT}` (ADR 0004, ADR 0046), and the server's name is `plugin:{plugin}:{server}` as print mode names it. Verify: a new shell test that replays the fixture.
- [ ] AC3 Given the assembly after this ticket, then it has no input that turns plugin tool servers off for either client. Verify: a review of the assembly's launch inputs, and print mode's plugin tests (`apps/cli/tests/plugins.rs`, and the tests that use `apps/cli/tests/common/mcp_plugin.rs`) pass unchanged.
- [ ] AC4 Given the shell launched with `--strict-mcp-config` and a `--plugin-dir` plugin that declares a server, then the shell starts no plugin server, as print mode does (`apps/cli/src/main.rs`, the `strict_mcp_config` check before `plugins::mcp_servers`). Verify: a new shell test.

## Test seam

A shell test at the highest seam that shows the behaviour: an in-crate shell test, or a pseudo-console test in a `terminal_*` target, replaying the fixture. The existing tests guard the rest (SC1). This drift fix is a chain of its own, which this ticket ends, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds this ticket before main fast-forwards to it (SC2, R22).

## Edge cases to pin

- A plugin server starts with the Session's entrypoint, as the shell's other servers do (D43). It is not the print entrypoint that `main.rs` passes today.
- Print mode keeps withholding, in an untrusted Workspace, what only the Workspace's own settings enable (ADR 0052, `Plugin::withheld`). The shell needs no such case: it ends when the trust question is declined and loads plugins as trusted (`apps/cli/src/adapters/input/tui/dialogs.rs`, `apps/cli/src/adapters/input/tui/building.rs`).
- If the fixture shows that the comparator's shell does not start plugin tool servers, stop after AC1: keep the fixture, change no code, and report. The spec's owner then withdraws R14 with that reason.
- If no evidence can be recorded, stop before any code change and report what blocked the measurement; R14 stays open.

## Scope

Owns: engine/session-assembly, shell/launch.
Touches shared: the assembly's launch inputs, which 44 changes next.
Out of scope: starting the servers of marketplace plugins in either client (a separate behaviour, F10 R49 and R54); plugin agents in print mode (44); what the Model is told about servers that need a sign-in (48).

## Hints (may be stale)

- Print mode reads plugin servers with `plugins::mcp_servers` from `crates/ryuzi-engine/src/adapters/output/plugins.rs`, and passes them to `mcp::Client::start` in the print arm of `apps/cli/src/main.rs`. The shell builds its server list in `apps/cli/src/adapters/input/tui.rs` through `mcp::Startup::servers`, which has no plugin entry today.
- `tools/mcp-peer` is the project's stdio test server. The existing print tests use it as a plugin server in `apps/cli/tests/common/mcp_plugin.rs`.
- The shell's pseudo-console helpers are in `apps/cli/tests/common/shell.rs`; the plugin terminal tests are `apps/cli/tests/terminal_plugins.rs` and `apps/cli/tests/terminal_plugin_panel.rs`, both in the ticket test command.

## Open questions

None.
