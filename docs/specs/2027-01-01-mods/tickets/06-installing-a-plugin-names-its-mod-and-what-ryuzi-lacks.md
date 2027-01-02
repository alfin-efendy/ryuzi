---
id: mods/06
type: story
title: "Installing a plugin names its mod and what Ryuzi lacks"
status: ready-for-agent
blocked_by: [04]
covers: [R6, R11, S6]
areas: [mods/install]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: Installing a plugin names its mod and what Ryuzi lacks

## Outcome

A user who installs a plugin with a mod reads that the mod runs with his rights and which of its parts Ryuzi does not have. Demo path: install a plugin whose mod names `$.model.complete`, read the two lines, and read the second one again in the Errors tab of `/plugin`.

## Why

The warning is the only moment before the code runs, and a mod must not silently do less than its author wrote. Spec: mods R6, R11, S6.

## Interfaces

Consumes (exists at this ticket's base):
- the table of names, with its blocks of lines (from 02)
- the syntax tree of each file of a mod (from 03)
- the Errors tab of `/plugin` with one line for a plugin that did load and whose mod did not (from 04)
- `plugin install` with its output and its `--json` object (existing).
Produces (exact, because 17 and 42 build on it):
- the scan of a mod's files, which gives the names that the mod uses and the literal names that it passes to `$.env.get`
- the two lines of S6: `This plugin brings a mod: code that runs inside Ryuzi with your rights and does not ask.` and `Ryuzi does not have everything this mod uses: … The rest of it runs.`

## Acceptance criteria

- [ ] AC1 Given `plugin install` of a plugin with a mod, then the output holds the line about the mod once. A plugin without a mod gives no such line, and `--plugin-dir` gives none. Verify: a test at AS1 for the three.
- [ ] AC2 Given a mod that names `$.model.complete`, hooks `session.append` and takes `Markdown` from `$.ui.resolve(e)`, then the second line reads `Ryuzi does not have everything this mod uses: $.model.complete, session.append, Markdown. The rest of it runs.` in the install's output. Verify: a test at AS1.
- [ ] AC3 Given the same plugin in a Session, then the Errors tab of `/plugin` shows that line, and `plugin_errors` has no entry for it. Verify: a test at AS2 and one at AS5.
- [ ] AC4 Given a mod with 14 missing parts, then the line names 10 of them and ends its list with `and 4 more`. Given one that lacks nothing, then there is no second line. Verify: a test at AS1.
- [ ] AC5 Given `--json`, then the object has the two lines as `modWarning` and `modMissing`, each left out when there is nothing to say, and nothing else is printed. Verify: a test at AS1.
- [ ] AC6 Given `session.attach`, `session.detach` or a prop that the contract says has no effect, then the line does not list it. Given `on('*', …)` or `on('prompt.*', …)`, then it lists the pattern. Verify: a test at the scan's interface.

## Test seam

AS1 of the root spec for the install, AS2 on conhost for the panel, AS5 for `system/init`, and the scan's own interface (files go in, names come out).

## Edge cases to pin

- A name in a comment or a string is not a use, and a name taken apart as `const { fs } = $` is one.
- The install reads the mod's files and runs none of them.
- A mod that cannot be read for its names is installed, and the line about the mod still stands.

## Scope

Owns: mods/install.
Touches shared: the output of `plugin install` and the `/plugin` panel.
Out of scope: the same lines at an update and in the panel's own install (42).

## Open questions

None.
