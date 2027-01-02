---
id: mods/04
type: story
title: "A mod that cannot load says why, and the switches keep mods off"
status: ready-for-agent
blocked_by: [02, 03]
covers: [R7, R8]
areas: [mods/failures]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: A mod that cannot load says why, and the switches keep mods off

## Outcome

A user whose mod does not load reads the reason in the Errors tab of `/plugin`, and a user who wants no mods has none. Demo path: start the shell with a mod that has a syntax error, open `/plugin`, and read the Errors tab. Then start it with `--safe-mode`.

## Why

A failed mod costs only itself, and the user must be able to see why it is not there. Spec: mods R7, R8, S6 (the reasons).

## Interfaces

Consumes (exists at this ticket's base):
- the entry of a mod that did not load: type `generic-error`, the plugin's name, the path of the mod's file, and the message `The mod did not load: <reason>. The rest of the plugin is loaded.` (from 01)
- the module loader: the mod's file and every file it imports, each read, translated and checked once (from 03)
- the list of the event names of 2.1.358 that are not in the contract, so that an unknown name can be told from a missing one (from 02)
- `--safe-mode`, `disableAllHooks`, the trust of a Workspace and the plugins that an untrusted one enables (existing).
- `--bare` as an accepted option without effect. f10-extensions-and-hooks/16 gives it its effect on hooks. Whichever of the two lands second uses the other's reading of the option and of `RYUZI_SIMPLE` (existing).
Produces (exact, because 05 and 06 build on it):
- the reasons of a load failure, each with the file and the line where there is one
- the Errors tab of `/plugin` with one line for a plugin that did load and whose mod did not

## Acceptance criteria

- [ ] AC1 Given each reason of the list under S6 except the 10 seconds (05) and the options (17), then the entry names it in Ryuzi's words, with the file, and with the line for a syntax error, an import that is not allowed and an `import()`. The cases are: a file that is not there, lies outside the plugin's folder or has another ending; a file over its limit; `modules` with two files; a syntax error; an import that is not allowed; no `register`, or one that threw, with its message; and an event name that 2.1.358 does not have. Verify: a test at AS5 with one plugin for each case.
- [ ] AC2 Given a link inside the plugin's folder that leads outside it, then the mod does not load and no file behind the link is read. Verify: a test at AS5.
- [ ] AC3 Given a mod that did not load, then the reason stands in the Errors tab of `/plugin`, in `plugin_errors` of `system/init` and in the debug log. The plugin stands among the loaded ones in the Installed tab, and no notice appears at the start. Verify: a test at AS2 for the panel and one at AS5 for the record.
- [ ] AC4 Given a plugin that is switched off, `--safe-mode`, `disableAllHooks: true` in the settings in force, or a Workspace that is not trusted and enables the plugin itself, then the mod does not load, its file is not opened, and there is no entry about it. Verify: a test at AS5 for each, with a mod that would write a file.
- [ ] AC5 Given `--bare` or `RYUZI_SIMPLE=1`, then the mod of an installed plugin does not load, and the mod of a `--plugin-dir` folder does. Verify: a test at AS5 for both.
- [ ] AC6 Given two plugins with the same name, then the mod of the one that loads first runs and the other's file is not opened. Verify: a test at AS5 with a `--plugin-dir` folder and an installed plugin of one name.
- [ ] AC7 Given a plugin whose mod failed, then its settings hooks, commands, skills, agents and servers are there. Verify: a test at AS5 with a PreToolUse hook that leaves a mark.

## Test seam

AS5 of the root spec: plugin folders in a temporary profile, observed through `system/init` and files. AS2 on conhost for the panel.

## Edge cases to pin

- A reason that holds text from the mod, such as the message of a thrown error, has its control characters removed and stays on one line.
- `disableAllHooks` of a source that an untrusted Workspace brings counts as it does for hooks today.

## Scope

Owns: mods/failures.
Touches shared: the list of plugin errors and the `/plugin` panel.
Out of scope: the 10 seconds of loading (05), options that do not fit (17), the list of missing parts (06), and managed switches, which wait for f09-settings-and-policy/26.

## Hints (may be stale)

- `apps/cli/src/adapters/input/tui/plugin_panel.rs` shows every entry of the failures under "Needs attention" too, which is wrong for a plugin that did load.
- `Commands::read` in `crates/ryuzi-engine/src/adapters/output/hooks.rs` decides `disableAllHooks`, and `withheld` in the plugin loader decides the trust.

## Open questions

None.
