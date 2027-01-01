---
id: f10-extensions-and-hooks/83
type: story
title: "dataviz guides a chart and checks its colours"
status: ready-for-agent
blocked_by: [79]
covers: [R42]
areas: [skills/dataviz]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 83: dataviz guides a chart and checks its colours

## Outcome

Before the Model draws a chart it loads `dataviz`, which helps it choose the form, gives it a palette that colour-blind readers can tell apart, and brings a script that checks any other palette. Demo path: type `/dataviz` with a request for a bar chart of four numbers, and run the check on the palette that the page uses.

## Why

Ryuzi has no `dataviz`. Spec: f10-extensions-and-hooks R42, ADR 0109. What the reference does, by static reading of 2.1.337 (chunk-q28p4etq.js, the registration of `ufs`, and chunk-zx4z68af.js) and the files of 2.1.358:

- The skill is for a person and for the Model, and its description tells the Model to load it before the first line of chart code, in any library.
- It is a procedure: the form that fits the data, a colour for each job (identity, size, direction, state), the check of the palette, the marks, the reading aids, accessibility, and a look at the drawn result.
- It brings nine files: seven texts on form, colour, marks, components, interaction, the default palette and common faults, and the same check as a JavaScript and a Python script.
- The check reads hex colours, the mode and the surface. It measures lightness, chroma, the distance between neighbours as seen with two kinds of colour blindness, the distance for other readers, and the contrast, and says pass or fail for each.

## Interfaces

Consumes (exists at this ticket's base):
- `the files of a bundled skill` (from 79)
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, then the requests are recorded for `/dataviz` with and without a sentence and for a Skill call, with the names and sizes of the skill's files. Verify: the new fixture tests/fixtures/extensions/dataviz-skill-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the skill, then it is listed and loaded as recorded, and its body holds the steps of the Why in Ryuzi's words (ADR 0025, ADR 0079) with these rules: one axis, colours in a fixed order and never invented for a ninth series, one hue for size, two hues with a neutral middle for direction, a legend from two series on, and numbers that were made up are marked as such. Verify: a test at AS1 reads the request and the files.
- [ ] AC3 Given Ryuzi's default palette for light and for dark, then its own check passes for both on their surfaces. Verify: a test runs the script on the values of the palette's file.
- [ ] AC4 Given the check, then it is Ryuzi's own code, runs with Node and with Python from the skill's folder without a package, and prints one line for each measure and an exit status other than 0 when one fails. Given two colours that deuteranopes cannot tell apart, an almost grey colour, a colour too light for its surface or a text that is no hex colour, then it fails or refuses and says which. Verify: a test for each case with both scripts, which agree on every case. Where neither program is there, the test is skipped and the body tells the Model how to go on without the check.
- [ ] AC5 Given an artifact or another surface that Ryuzi does not have, then no file names it. Verify: a search of the files for the vendor's product names finds nothing.
- [ ] AC6 The skill was tried on a real Model on one task: a page with a bar chart of four named numbers. The page has one axis, readable labels and colours that pass the check. Verify: manual: the pull request names the Model and holds a picture. The run needs the owner's yes.
- [ ] AC7 The ledger row of R42 cites the new fixture and tests and loses the skill from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec for the skill, and the scripts run as programs with their output and exit status.

## Edge cases to pin

- One colour alone has no neighbour to compare, and the check says so.
- The formulas of colour distance and of colour blindness come from published work, which the script's head names with its licence, as `THIRD_PARTY_NOTICES.md` asks.

## Scope

Owns: skills/dataviz.
Touches shared: none.
Out of scope: drawing in the terminal (F02), and the vendor's artifacts (F14).

## Open questions

None.
