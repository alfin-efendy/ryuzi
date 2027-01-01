---
id: f03-command-and-mention-discovery/18
type: story
title: "Tab completes a command name inside a prompt"
status: ready-for-agent
blocked_by: []
covers: [R31]
areas: [discovery/command-in-a-prompt]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: Tab completes a command name inside a prompt

## Outcome

With the cursor at the end of `/sim` in the middle of a prompt, Tab completes the only skill or prompt command that matches, or opens a list of several. Demo path: with a skill `simplify`, type `tidy the code and then /sim` and press Tab. The draft ends in `/simplify `.

## Why

Ryuzi opens the menu only at the start of the draft and does nothing on Tab elsewhere. In the reference a slash after white space or after `。`, `、`, `？` or `！` starts such a name when the draft does not begin with one of a few commands. Tab takes the only match, and with several it opens a list of the type `mid-command` that follows the typing (chunk-7efwbsvy.js, `iN`, `GG`, `BRe`). Spec: f03-command-and-mention-discovery R31.

## Interfaces

Consumes (exists at this ticket's base):
- The command table and its filter, and the list rows of the menu (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with the skills `simplify`, `simple-notes` and `review-all`, when `tidy /rev`, `tidy /sim`, `tidy /`, `tidy /nosuch`, `a/rev`, `/help /rev` and `tidy/rev` are typed and Tab, Down, Enter, Esc and a further letter follow, with the cursor at the end and inside the name, then the draft, the rows and the cursor after each key are recorded. Verify: the new fixture tests/fixtures/discovery/command-in-a-prompt-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each step, then the draft, the rows and the cursor equal the recording, and the list holds the recorded kinds of command only. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given no list open and no such name at the cursor, then Tab does what it does today. Verify: the existing composer tests pass.
- [ ] AC4 Given the prompt is submitted, then it goes out as typed, and no command runs because of the name. Verify: a test reads the request.
- [ ] AC5 The ledger row of R31 has the state `delivered` with the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: discovery/command-in-a-prompt.
Touches shared: the composer's Tab key.
Out of scope: what a skill name inside a submitted prompt tells the Model (F10).

## Open questions

None.
