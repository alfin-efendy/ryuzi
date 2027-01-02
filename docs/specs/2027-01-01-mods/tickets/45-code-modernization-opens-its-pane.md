---
id: mods/45
type: task
title: "`code-modernization` opens its pane and its commands work"
status: ready-for-agent
blocked_by: [43]
covers: [SC2]
areas: [mods/code-modernization]
size: S
risk: medium
human_gate: review
runs: main-checkout
tracker_key: ""
tracker_url: ""
pr: ""
---

# 45: `code-modernization` opens its pane and its commands work

## Outcome

`code-modernization` 1.2.0, installed from its public marketplace without a change, opens its `Modernization` pane in Ryuzi, and its commands do what its own guide says. Demo path: install it, start Ryuzi at 160 by 40 in a Workspace with an `analysis/` folder, and read the pane.

## Why

This is the second half of the aim, with a mod in TypeScript that uses `$.fs`, `$.store` and the library. Spec: mods SC2.

## Interfaces

Consumes (exists at this ticket's base):
- a table of names without an entry that is not yet built (from 43)
- `$.fs` with `read`, `write`, `remove`, `rename`, `copy`, `list`, `exists`, `stat` and `ancestors` (from 18)
- `$.prompt.submit`, `$.prompt.fill` and `$.turn.abort` (from 22)
- `pluginPanes.asked` in the global state file: the panes that the user opened, at most 64 (from 34)
- `$.ui.toast` and `$.ui.status`, and `$.ui.log` as a dim line of the transcript (from 39)
Produces (exact):
- the record of the run: the commands, the screens and the faults that it found

## Acceptance criteria

- [ ] AC1 Given the plugin installed by `plugin install` from its public marketplace, then the install names no missing part, and the files in Ryuzi's folder equal those of the marketplace. Verify: the output, and a comparison of the two folders.
- [ ] AC2 Given a Workspace with an `analysis/` folder at 160 by 40, then the `Modernization` pane opens at the start and shows what stands in the folder. Given a Workspace without it, then no pane opens. Verify: run by hand with pictures of both.
- [ ] AC3 Given `/modernize-panel`, `/modernize-review-pane` and `/modernize-sign`, then each does what `hooks/README.md` of the plugin says. Verify: run by hand, with one line and one picture for each sentence of that guide that names an effect.
- [ ] AC4 Given a Read of an analysed file, then the request after it carries the mod's context. Verify: run by hand against a recording Provider endpoint, with the part of the request in the pull request.
- [ ] AC5 Given a fault that the run finds in Ryuzi, then it is fixed here with a test that fails without the fix, or has a ticket of its own when it is larger than this one. Verify: the list of faults in the pull request.

## Test seam

No test: the run uses a published plugin and, for the commands that start a Turn, a real Provider. Each fault gets its own test at the seam of the part that it is in.

## Edge cases to pin

- The same Workspace at 100 by 40: the pane comes only after the command.

## Scope

Owns: mods/code-modernization.
Touches shared: none.
Out of scope: what the plugin's agents write, and a change to the plugin.

## Hints (may be stale)

- A run on a real Provider costs tokens and needs the owner's yes before it starts.

## Open questions

None.
