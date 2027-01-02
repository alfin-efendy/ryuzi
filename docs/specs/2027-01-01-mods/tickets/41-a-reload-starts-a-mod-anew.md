---
id: mods/41
type: story
title: "A reload starts a mod anew, and a switched-off plugin takes its mod along"
status: draft
blocked_by: [13, 16, 21, 32, 35]
covers: [R9, R15]
areas: [mods/reload]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: A reload starts a mod anew, and a switched-off plugin takes its mod along

## Outcome

`/reload-plugins` starts a changed mod anew, its state and its panes stay, and it brings back a mod that Ryuzi had switched off. A plugin that the user switches off takes its mod along at once. Demo path: open the pane of a mod, change a text in its file, run `/reload-plugins`, and see the new text in the same pane.

## Why

The line about a mod that was switched off promises that `/reload-plugins` starts it again. Spec: mods R9, R15.

## Interfaces

Consumes (exists at this ticket's base):
- the event `session.end` with its `reason`, `sessionId` and `resume.id`, raised for all mods or for one (from 13)
- timers that stop when their mod ends (from 16)
- a new kind of journal record with `plugin`, `key`, `id` when there is one, and `value` (from 21)
- the row of tabs, and the order in which the keys visit the panes (from 32)
- the event `ui.close` with its `origin` and `value`, and the answer of `$.ui.open` with `wait` (from 35)
- The reload of a running Session's plugins, and the switch and the removal of a plugin in `/plugin` (f10-extensions-and-hooks/40, 35 and 71).
Produces (exact, because 43 to 45 may use it):
- one mod that starts anew or ends while the others run on

## Acceptance criteria

- [ ] AC1 Given a mod whose file or whose options changed, when `/reload-plugins` runs, then its `register` and its `session.start` run again, its variables and timers are gone, and `$.state` and `$.store` hold what they held. Given a mod that did not change, then it runs on. No `session.end` is raised. Verify: a test at AS2 with two mods.
- [ ] AC2 Given an open pane of that mod, then it stays in its place with its last tree until the new files draw. Given new files that do not load, then the pane closes, and the reason stands in the Errors tab. Verify: a test at AS2 for both.
- [ ] AC3 Given a mod that Ryuzi had switched off, then `/reload-plugins` starts it although its files did not change. Verify: a test at AS2.
- [ ] AC4 Given that the user switches the plugin off or uninstalls it in `/plugin`, then its mod hears `session.end` with the reason `unload`, its panes close with the origin `unload`, its band and its commands go, and the other mods run on. Verify: a test at AS2 for both.
- [ ] AC5 Given a tool call that waits in a hook of the old mod when the reload runs, then the call ends with the old hook's answer or goes on as if it were skipped, and never runs twice. Verify: a test at AS5.

## Test seam

AS2 of the root spec with a plugin folder that the test changes, and AS5 for the tool call.

## Edge cases to pin

- A command that the new files no longer register goes from the menu.
- Two reloads at once load the newest files once.
- A reload in a print run acts as f10-extensions-and-hooks/40 has it for the other parts of a plugin.

## Scope

Owns: mods/reload.
Touches shared: the reload of plugins and the `/plugin` panel.
Out of scope: loading a mod again when its file is saved, which belongs to the second spec.

## Open questions

- Waits for f10-extensions-and-hooks/40, f10-extensions-and-hooks/35 and f10-extensions-and-hooks/71. The ticket set cannot hold an edge to another spec. This ticket becomes `ready-for-agent` once they are done. Nothing else is open.
