---
id: engine-session-and-turn/44
type: story
title: "Print mode offers the agents of installed plugins"
status: ready-for-agent
blocked_by: [43]
covers: [R15, SC1, SC2, SC4, R21, R22]
areas: [engine/session-assembly, print/launch]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 44: Print mode offers the agents of installed plugins

## Outcome

When a plugin that the launch loads declares an agent, print mode offers it to the Model with the user's and the project's agents, as the shell does today, provided the comparator's print mode does the same. The launch input that kept plugin agents out of print mode is gone. "Loaded plugins" are the plugins in `plugins::load`'s inventory: those from `--plugin-dir` and the enabled plugins of a marketplace.

The shell is the model: print mode offers the same agent types, under the same names and in the same order as the shell lists them for the same launch, through the same merge (`agent::merged`, ADR 0066's order). The names `<plugin>:<agent>` and the comparator's order are F10 R73's, which `f10-extensions-and-hooks/43` delivers for both clients. This ticket does not decide them.

Demo path: run `ryuzi -p hello --plugin-dir <plugin>` against the mock Provider, where the plugin declares an agent, and read the first request's environment text. It lists the plugin's agent among the agent types.

## Why

The second drift of the spec's table: the shell adds plugin agents and print mode does not. Spec: engine-session-and-turn R15, SC1, SC2, SC4, R21, R22; D9, D15, D36.

## Interfaces

Consumes (exists at this ticket's base):
- The assembly starts the tool servers of installed plugins for both clients; the launch input for plugin tool servers no longer exists (from 43)
Produces (exact, because 50 builds on it):
- The assembly offers the agents of installed plugins for both clients; the launch input for plugin agents no longer exists.

## Acceptance criteria

- [ ] AC1 Given the comparator, when this ticket starts, then its behaviour is recorded before any code changes, by the procedure of the epic's Binding constraints: the reference build's print mode, run directly, with `tools/mock-provider` as the Provider, with one plugin from `--plugin-dir` and one plugin installed from a marketplace and enabled in the user's settings, each declaring one agent. The `--plugin-dir` case is already in the agent case of `tests/fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json`; the new fixture, under `tests/fixtures/extensions/<name>.json`, adds the installed plugin. Each record keeps the agent line (name, description, tools) and the position of the line among the agent types; the comparator's heading and list prose are recorded by placeholder and length (ADR 0025, ADR 0011). Verify: the fixture is in the first commit of the pull request, before any code change.
- [ ] AC2 Given a plugin from `--plugin-dir` that declares an agent, when print mode sends its first request, then the environment text lists the plugin's agent as one line with the description and the tools the fixture records for it, and the name and the place that the shell's list gives it. The test does not assert the heading or the other list prose, which are Ryuzi's own (ADR 0066, ADR 0025). The same holds for an installed plugin that is enabled. Verify: a new integration test in `apps/cli/tests/tool_loop/agent.rs`, with the expected name taken from the shell's list so that it holds whatever name `f10-extensions-and-hooks/43` gives.
- [ ] AC3 Given the test `apps/cli/tests/tool_loop/agent.rs::plugin_agents_are_no_types`, which pinned this drift (it asserts that print mode refuses the plugin's agent as unknown), then its expectation changes in this ticket, and the pull request names it with the AC1 fixture as the evidence (SC1). Verify: the test no longer asserts that the plugin's agent is absent from the first request, and `./tools/test/test.ps1 --test tool_loop` passes.
- [ ] AC4 Given the assembly after this ticket, then it has no input that turns plugin agents off, and both clients offer them. Verify: a review of the assembly's inputs; the shell's plugin tests pass unchanged.

## Test seam

An integration test of print mode in `apps/cli/tests/tool_loop/agent.rs`, replaying the fixture. The ticket's run also includes `./tools/test/test.ps1 --test tool_loop`, because the test of AC3 lives in that target and the ticket command does not list it. The existing tests guard the rest (SC1). This drift fix is a chain of its own, which this ticket ends, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds this ticket before main fast-forwards to it (SC2, R22).

## Edge cases to pin

- A plugin that print mode withholds in an untrusted Workspace (`Plugin::withheld`, ADR 0052) still offers its agents. ADR 0052 withholds only hooks and tool servers, and an agent file is data that runs no command, as ADR 0066 holds for the project's agent files.
- If `f10-extensions-and-hooks/43` has landed first, the names it gives are already in the shell's list, and the test of AC2 follows them. If this ticket lands first, `f10-extensions-and-hooks/43` replaces the test of AC2 with its own.
- If the fixture shows that the comparator's print mode does not offer plugin agents, stop after AC1: keep the fixture, change no code, and report. The spec's owner then withdraws R15 with that reason.
- If no evidence can be recorded, stop before any code change and report what blocked the measurement; R15 stays open.

## Scope

Owns: engine/session-assembly, print/launch.
Touches shared: the assembly's launch inputs, which 50 changes next; the print agent merge in `apps/cli/src/main.rs` and the test `plugin_agents_are_no_types`, which `f10-extensions-and-hooks/43` changes too.
Out of scope: plugin tool servers (43); the names `<plugin>:<agent>` and the comparator's order (`f10-extensions-and-hooks/43`); sub-agent turn limits (D19).

## Hints (may be stale)

- The shell adds plugin agents with the loaded plugins' `agents()` in `apps/cli/src/adapters/input/tui.rs`; print mode merges only `agents::user()` and `agents::project()` in the print arm of `apps/cli/src/main.rs`.
- The agent list is not in the Agent tool's description. `append_listings` in `crates/ryuzi-engine/src/application/tools.rs` appends it to the first request's environment text, and the existing test reads it with `environment(&first)`.

## Open questions

None.
