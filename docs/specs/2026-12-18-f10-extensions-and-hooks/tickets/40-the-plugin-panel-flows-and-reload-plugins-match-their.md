---
id: f10-extensions-and-hooks/40
type: story
title: "Plugin changes reach the running session"
status: ready-for-agent
blocked_by: []
covers: [R67]
areas: [plugins/reload]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: Plugin changes reach the running session

## Outcome

A plugin that is installed, changed or switched while a session runs is there without a restart: new ones load by themselves, and `/reload-plugins [--force]` takes up the rest and reports what it loaded. Demo path: run `plugin install` in a second terminal and type `/` in the first.

## Why

`/reload-plugins` is a row of the command table only, and a running shell keeps the plugins it started with. Spec: f10-extensions-and-hooks R67.

The changelog changed three things since 2.1.337:

- 2.1.339: "Changed open sessions to load newly installed plugins on their own, instead of asking or waiting for `/reload-plugins`".
- 2.1.349: a project's plugin that is enabled and not installed is loaded by `/reload-plugins` and no longer at start.
- 2.1.352: "Fixed `/reload-plugins` not restarting a plugin's local MCP server that had failed to start".

## Interfaces

Consumes (exists at this ticket's base):
- The `/reload-plugins` row of the command table, with the argument hint `[--force]` (existing).
- `/reload-skills` and the live discovery of skills and commands (existing).
- The plugin loader, the hooks, agents and tool servers of a loaded plugin (existing).
Produces (exact, because 70 builds on it):
- the reload of the running Session's plugins, which a command, the panel and a watched change all call, and which returns the report line

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in the shell at 120x40 and as `-p "/reload-plugins"`, with a directory marketplace on disk, then the rows, `system/init` and the next request are recorded for: `/reload-plugins` and `/reload-plugins --force` after a plugin changed a skill, a hook and a tool server; a plugin that another process installs, disables and uninstalls while the shell is idle and while a Turn runs; a plugin server that failed to start and can start now; a project's plugin that is enabled and not installed; and `CLAUDE_CODE_PLUGIN_DIR_WATCH` and `CLAUDE_CODE_ENABLE_BACKGROUND_PLUGIN_REFRESH`, each set and unset, with a change in a `--plugin-dir` folder. The fixture holds the report line (`Reloaded:` with its counts of plugins, skills, agents, hooks and plugin servers) and the warning that a reload gives when it changes a plugin server's tools, so that the next message reads the whole conversation again and `--force` applies it anyway. Verify: the new fixtures tests/fixtures/extensions/plugin-reload-120x40.json and tests/fixtures/extensions/plugin-reload-print.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given a plugin that another process installs, when the shell is idle, then its skills, commands, agents, hooks and servers are there within the recorded time, with the recorded row and without a question. While a Turn runs, they come as recorded and not in the middle of a request. Verify: a test at AS2 for both cases compares the fixture.
- [ ] AC3 Given a change that waits, when `/reload-plugins` runs, then the session's plugins, skills, commands, agents and hooks follow it, and the report line and the warning equal the recording with the product's name replaced. Verify: a test at AS2 and one at AS1 compare the fixtures.
- [ ] AC4 Given a plugin's local server that had failed to start, when `/reload-plugins` runs, then it is started again and its tools are offered. Verify: a test at AS2 with a mock server that fails once.
- [ ] AC5 Given a project's plugin that is enabled and not installed, then `/reload-plugins` fetches and loads it in a trusted workspace as recorded, and loads nothing in one that is not trusted (ADR 0052). Verify: a test at AS2 for both.
- [ ] AC6 Given `RYUZI_PLUGIN_DIR_WATCH` and `RYUZI_ENABLE_BACKGROUND_PLUGIN_REFRESH` (ADR 0004), then a change on disk is taken up as the fixture shows for each variable set and unset. Verify: a test for each at AS2.
- [ ] AC7 The ledger row of R67 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 on conhost, as the root spec defines it, and AS1 for the print run of `/reload-plugins`.

## Edge cases to pin

- A plugin that is uninstalled while one of its skills runs ends that skill's Turn as recorded, and nothing of it can start again.
- A plugin whose files are half written is not loaded until they settle.

## Scope

Owns: plugins/reload.
Touches shared: the hooks, skills, agents and tool servers that a Session holds, and the entry of `/reload-plugins` in the table of f01-cli-and-print/28 that says how print mode answers a built-in command.
Out of scope: The screens of `/plugin` (70 to 72), the command-line `plugin` forms, and the remote form of `/reload-plugins`, which serves the vendor's hosted sessions (deferred, R70).

## Hints (may be stale)

The `/reload-plugins` row is in `crates/ryuzi-engine/src/domain/command.rs`, and the watch of the skill folders in `crates/ryuzi-engine/src/adapters/output/commands/watch.rs`.

## Open questions

None.
