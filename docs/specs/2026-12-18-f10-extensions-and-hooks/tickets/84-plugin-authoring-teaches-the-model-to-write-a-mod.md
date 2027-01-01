---
id: f10-extensions-and-hooks/84
type: story
title: "plugin-authoring teaches the Model to write a mod"
status: draft
blocked_by: [25]
covers: [R42]
areas: [skills/plugin-authoring]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 84: plugin-authoring teaches the Model to write a mod

## Outcome

When a user asks for a change of Ryuzi's own interface, the Model loads `plugin-authoring` and writes a mod that loads. Demo path: none until Ryuzi runs mods.

## Why

ADR 0109 ships `plugin-authoring`. The skill of the reference teaches one thing: how to write a mod, a plugin whose hooks module runs inside the program. Its text, its examples and its types are about the interface of such a module, and it starts a watch that loads the mod as it is written (chunk-16ng3sg7.js, and the skill's file of 2.1.358). Ryuzi does not run mods yet (73). A skill that taught them now would make the Model write plugins that do nothing. Spec: f10-extensions-and-hooks R42.

## Interfaces

Consumes (exists at this ticket's base):
- `the table of bundled skills` (from 25)
- The interface of a hooks module, its types and its live reload, from the spec of mods (not at this base).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given Ryuzi runs mods, then `plugin-authoring` is listed and loaded as the reference has it, and its body and examples teach the interface that Ryuzi has, in Ryuzi's words (ADR 0025, ADR 0079). Verify: each example loads, and its tests pass, in a test at AS5.
- [ ] AC2 The skill was tried on a real Model on one task: a pane that shows the time. The mod that the Model writes loads without a fault. Verify: manual: the pull request names the Model and holds the mod. The run needs the owner's yes.
- [ ] AC3 The ledger row of R42 cites the new tests and loses the skill from its gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the plugin folders of the examples in a temporary profile.

## Scope

Owns: skills/plugin-authoring.
Touches shared: none.
Out of scope: running mods (the spec of mods), and the scan for secrets that the reference runs before a mod is shared, which that spec decides.

## Open questions

- This ticket waits for the spec of mods, which follows (owner, 2027-01-01) and gives the interface that the skill teaches.
