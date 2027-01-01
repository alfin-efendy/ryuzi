---
id: f10-extensions-and-hooks/73
type: story
title: "A plugin with a hooks module loads without it and says so"
status: ready-for-agent
blocked_by: []
covers: [R80]
areas: [plugins/mods]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 73: A plugin with a hooks module loads without it and says so

## Outcome

A plugin that brings a hooks module, called a mod, loads with its other parts, and Ryuzi says that the module does not run. Demo path: start `ryuzi --plugin-dir <folder> -p "hello" --output-format stream-json --verbose` with such a plugin and read `plugin_errors` in `system/init`.

## Why

The owner decided on 2027-01-01 that Ryuzi runs mods, in a spec of its own that follows. This ticket holds what is true until then. The reference offers mods to everybody: the switch `tengu_plugin_hooks_modules` is on by default (chunk-55dajbje.js), and `hooks/hooks.json` "must have `hooks` (the hook matchers) or `modules` (hooks modules), or both" (chunk-w5hzhzjk.js). Ryuzi reads `hooks` of that file (`hook_files` in `crates/ryuzi-engine/src/adapters/output/plugins.rs`) and ignores `modules` without a word. So a user who installs a plugin that draws a pane sees nothing and learns nothing. Spec: f10-extensions-and-hooks R80.

## Interfaces

Consumes (exists at this ticket's base):
- The plugin reader with its `hooks/hooks.json`, and the list of plugin errors in `system/init`, with the rules for a plugin that did not load (existing, `crates/ryuzi-engine/src/domain/plugin.rs`).
- The Errors tab of `/plugin` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a plugin whose `hooks/hooks.json` has `modules` with one path and no `hooks`, when Ryuzi starts, then the plugin is in `plugins` of `system/init`, its commands, skills, agents and tool servers are there, and `plugin_errors` has one entry with the plugin's name, the type `generic-error`, the path of the module and a message in Ryuzi's own words: Ryuzi does not run hooks modules, and the rest of the plugin is loaded. Verify: a test at AS5 with a `--plugin-dir` folder and one with an installed plugin.
- [ ] AC2 Given `hooks` and `modules` in one file, then the hooks run as before and the same entry is there. Verify: a test at AS5 with a PreToolUse hook that leaves a mark.
- [ ] AC3 Given the module's file, then Ryuzi neither opens nor starts it. Verify: a test at AS5 with a module that would write a file when it ran, and with a path that leads to no file, which changes nothing.
- [ ] AC4 Given the shell, then the Errors tab of `/plugin` shows the entry, and no notice interrupts the start. Verify: a test at AS2.
- [ ] AC5 Given a plugin that is switched off, or a workspace that is not trusted and enables the plugin itself, then there is no entry. Verify: a test at AS5 for both.
- [ ] AC6 The ledger row of R80 names the new tests as proof, has the state `partial`, and its gap says that the modules and `plugin test` wait for the spec of mods. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS5 of the root spec: versioned plugin folders in a temporary profile, observed through `system/init`. AS2 on conhost for the panel.

## Edge cases to pin

- `/reload-plugins` (40) reports the same entry once and not again at each reload.
- `plugin validate` (38) reads `modules` as the reference does and finds no fault in it.

## Scope

Owns: plugins/mods.
Touches shared: the list of plugin errors (an entry for a plugin that did load).
Out of scope: running a module, its interface and `plugin test`, which the spec of mods holds (owner, 2027-01-01), and the hook types of a settings file (02 to 16, 49 to 57).

## Open questions

None.
