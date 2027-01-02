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

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/extensions/plugin-reload-120x40.json and tests/fixtures/extensions/plugin-reload-print.json hold `/reload-plugins` and `--force` after a change, another process's changes while idle and during a Turn, a failed server, a project's plugin and the two variables, from 2.1.358. Verify: the fixtures exist and name the build, and `make docs-check` accepts them.
- [ ] AC2 Given a plugin that another process installs, when the shell is idle, then its skills, commands, agents, hooks and servers are there without a question, with the row `∷ Plugins: <id> installed and active.` (case t-other; 2 to 3 seconds after the install ended, case t-time). While a Turn runs, the row comes after the Turn, and the Turn's later request is unchanged (case t-during-install-long). Print mode loads them before its next Turn and writes the text as a `system/ui_log` line (case p-other). Verify: a test at AS2 for both cases compares the fixture.
- [ ] AC3 Given a change that waits, when `/reload-plugins` runs, then the session's plugins, skills, commands, agents and hooks follow it, and the report line and the warning equal the recording with the product's name replaced (cases t-change, t-warn-add, p-change). The warning comes only when a reload adds or removes a plugin server, tool search is off and a Turn has run (cases t-warn-add, t-warn-add-search, t-warn-fresh, t-config-nosearch). Print mode gives no warning, counts no plugin server and restarts none (case p-change). Verify: a test at AS2 and one at AS1 compare the fixtures.
- [ ] AC4 Given a plugin's local server that had failed to start, when `/reload-plugins` runs in the shell, then it is started again and its tools are offered (case t-fail). In print mode it is not started again (case p-fail). Verify: a test at AS2 with a mock server that fails once.
- [ ] AC5 Given a project's plugin that is enabled and not installed, then in a trusted workspace `/reload-plugins` loads one that lies inside its marketplace, and leaves one with its own git source not installed with `1 error during load. Run /plugin for details.` (cases p-fetch-gitmarket, p-fetch-url, t-project-gitmarket). It loads nothing in a workspace that is not trusted (ADR 0052). The reference's print mode loads it there too (case p-fetch-gitmarket-untrusted). Verify: a test at AS2 for both.
- [ ] AC6 Given `RYUZI_PLUGIN_DIR_WATCH` and `RYUZI_ENABLE_BACKGROUND_PLUGIN_REFRESH` (ADR 0004), then a change on disk is taken up as the fixtures show for each variable set and unset. For one `--plugin-dir` plugin a file change waits for `/reload-plugins` with every value. For a `--plugin-dir` folder of plugins the shell loads an added plugin and drops a removed one unless the watch variable is `0`, and print mode does so only when it is `1` (cases t-pd-unset, t-mods-unset, t-mods-watch0, p-mods, p-mods-watch1). The refresh variable changed nothing in any case. Verify: a test for each at AS2.
- [ ] AC7 The ledger row of R67 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 on conhost, as the root spec defines it, and AS1 for the print run of `/reload-plugins`.

## Edge cases to pin

- A plugin that is uninstalled while one of its skills runs does not end that Turn. Its command stays and still loads until `/reload-plugins`; then it is `Unknown command` (case t-skill-uninstall).
- A plugin that appears in a watched folder with a half written `plugin.json` gives the row `∷ <name>: new in <folder>\, not loaded; /plugin shows why` and loads once the file is whole (case t-mods-half).
- Disable, enable and uninstall by another process change nothing until `/reload-plugins` (cases t-other, t-enable). In print mode the report then adds `Plugin MCP server changes take effect in your next session.` and the removed server stays (case p-other).
- A held warning applies nothing. The same command warns again, and `--force` applies the reload (case t-warn-add).
- A changed plugin of a directory marketplace adds the line `<id> re-read from its folder: <path>` to the report, with the path under the home folder as `~` (case t-change).
- A reload restarts a plugin server only when its config changed. A change behind the same config is not seen (cases t-change, t-config-defer).
- `/reload-plugins` writes no install record for a plugin that it loads for a project (case p-fetch-gitmarket).

## Scope

Owns: plugins/reload.
Touches shared: the hooks, skills, agents and tool servers that a Session holds, and the entry of `/reload-plugins` in the table of f01-cli-and-print/28 that says how print mode answers a built-in command.
Out of scope: The screens of `/plugin` (70 to 72), the command-line `plugin` forms, and the remote form of `/reload-plugins`, which serves the vendor's hosted sessions (deferred, R70).

## Hints (may be stale)

The `/reload-plugins` row is in `crates/ryuzi-engine/src/domain/command.rs`, and the watch of the skill folders in `crates/ryuzi-engine/src/adapters/output/commands/watch.rs`.

## Open questions

None.
