---
id: mods/42
type: story
title: "An update and the panel of `/plugin` warn about a mod"
status: draft
blocked_by: [06]
covers: [R6, S6]
areas: [mods/update]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 42: An update and the panel of `/plugin` warn about a mod

## Outcome

A user reads the line about a mod when an update brings one for the first time, and when he installs or updates a plugin inside `/plugin`. Demo path: install a plugin without a mod, give its marketplace a version with one, run `plugin update`, and read the line.

## Why

Code that runs with the user's rights must not arrive without a word. Spec: mods R6, S6, D6.

## Interfaces

Consumes (exists at this ticket's base):
- the two lines of S6: `This plugin brings a mod: code that runs inside Ryuzi with your rights and does not ask.` and `Ryuzi does not have everything this mod uses: … The rest of it runs.` (from 06)
- `plugin update`, and the install and the update of a plugin in `/plugin` (f10-extensions-and-hooks/36, 70 and 71).
Produces (exact):
- the same two lines in the output of `plugin update` and in `/plugin`

## Acceptance criteria

- [ ] AC1 Given a version with a mod after one without, then the output of `plugin update` has the line about the mod once. Given a version with a mod after one with a mod, then it has not. Verify: a test at AS1 for both.
- [ ] AC2 Given an installed version whose mod names a part that Ryuzi lacks, then the second line stands in the output of its update. Verify: a test at AS1.
- [ ] AC3 Given an install and an update inside `/plugin`, then the panel's answer holds the same lines under the same conditions. Verify: a test at AS2 for both.

## Test seam

AS1 of the root spec for the command, and AS2 on conhost for the panel, each with a marketplace in a folder.

## Edge cases to pin

- An update that fails prints neither line.
- An update of several plugins at once names the plugin that each line is about.

## Scope

Owns: mods/update.
Touches shared: the output of `plugin update` and the `/plugin` panel.
Out of scope: the install by command (06).

## Open questions

- Waits for f10-extensions-and-hooks/36, f10-extensions-and-hooks/70 and f10-extensions-and-hooks/71. The ticket set cannot hold an edge to another spec. This ticket becomes `ready-for-agent` once they are done. Nothing else is open.
