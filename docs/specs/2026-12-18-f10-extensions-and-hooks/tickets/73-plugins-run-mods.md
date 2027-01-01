---
id: f10-extensions-and-hooks/73
type: story
title: "Plugins run mods"
status: draft
blocked_by: []
covers: [R80]
areas: [plugins/mods]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 73: Plugins run mods

## Outcome

A plugin whose `hooks/hooks.json` names a hooks module changes Ryuzi from inside: it draws panes, rows and a status entry, sets a theme, answers commands and acts on tool calls. Demo path: none until the question below is answered.

## Why

The reference calls such a plugin a mod, and offers it to everybody: the switch `tengu_plugin_hooks_modules` is on by default (chunk-55dajbje.js). The file `hooks/hooks.json` "must have `hooks` (the hook matchers) or `modules` (hooks modules), or both" (chunk-w5hzhzjk.js). The module is a TypeScript or JavaScript file that runs in the program, registers hooks such as `tool.call`, `prompt.submit`, `ui.render` and `command.run`, and calls an interface whose type file has 26,000 lines in 2.1.358. Ryuzi reads `hooks` of that file and nothing of `modules`. Spec: f10-extensions-and-hooks R80.

The changelog of 2.1.339 to 2.1.358 goes on with it: `$.model.complete` with messages, tools and `from` (2.1.339), floating boxes and clicks (2.1.346), messages that a compaction hook removed stay removed on a resume, and routine lines stay out of the transcript (2.1.347), `ui.offer` before a prompt suggestion (2.1.348), a `plugin test` that keeps the end of a long report (2.1.349), and `asApp` of `$.mcp.call`, its whole result and a theme that applies at once (2.1.353).

## Interfaces

Consumes (exists at this ticket's base):
- The plugin reader, which reads `hooks/hooks.json` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a plugin whose `hooks/hooks.json` names `modules`, when Ryuzi loads it before mods exist, then the plugin's other parts load, its module does not run, and one plugin error says that Ryuzi does not run hooks modules. Verify: a test at AS5 with such a plugin, whatever the answer below is.
- [ ] AC2 Given the answer that Ryuzi runs mods, then this ticket is replaced by a spec and tickets of its own, and R80 names them. Verify: read the spec row.

## Test seam

AS5 of the root spec for AC1: a versioned plugin folder in a temporary profile.

## Scope

Owns: plugins/mods.
Touches shared: none.
Out of scope: the hook types of a settings file (02 to 16, 49 to 57).

## Open questions

- Does Ryuzi run mods? No decision names them: f02/D17 says only that Ryuzi has no replacement for one of them. The choices:
  - a) Yes, by a spec of its own once the command hooks are done. Plugins with a module work as in the reference. It is the largest single piece of this family: a JavaScript engine inside the program, the interface of the type file, drawing by components, and `plugin test`.
  - b) Not before the first release: R80 becomes `deferred: after the first release`. Such a plugin loads without its module and says so (AC1).
  - c) Never: R80 is withdrawn with a reason of Ryuzi's own. A plugin that draws or rewrites from inside never works.
  - Recommendation: b) now, with AC1 built at once, and a) after the release.
