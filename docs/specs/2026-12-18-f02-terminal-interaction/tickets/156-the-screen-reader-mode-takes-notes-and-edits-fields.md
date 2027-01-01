---
id: f02-terminal-interaction/156
type: story
title: "The screen-reader mode takes a note at a permission prompt and edits its text fields"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [screen-reader/text-fields]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 156: The screen-reader mode takes a note at a permission prompt and edits its text fields

## Outcome

With a screen reader a permission prompt takes a note, and the text fields of menus delete a word and clear. Demo path: start `ryuzi --ax-screen-reader`, let the Model ask to run a command, type `2`, press Tab, write `use the test folder` and press Enter. The Model gets the note.

## Why

Four entries of the changelog change the fields of the mode. 2.1.348: "Added a note field to permission prompts in screen reader mode. Select an option, then press Tab", "Fixed Ctrl+Backspace, Option+Delete and Ctrl+W not deleting a word in menu text fields", and "Fixed screen magnifiers not following the selected row in `/diff` and other plugin panes. The cursor now moves to that row when `CLAUDE_CODE_ACCESSIBILITY=1` is set". 2.1.345: "Ctrl+C clears the text field in prompts". The decorated prompt of Ryuzi has the note (Tab to amend), and its mode for screen readers has not. Spec: f02-terminal-interaction R40.

## Interfaces

Consumes (exists at this ticket's base):
- The note of a permission prompt and what it sends (F08), and the fields of the mode (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, started with `--ax-screen-reader`, when a Bash and an Edit prompt get an option's number and Tab, a note, an empty note, Esc and a second Tab, and when the fields of a question's Other input, of `/permissions`, of `/resume` and of `/config` get words and Ctrl+Backspace, Ctrl+W, Ctrl+C once and twice, then the lines, the tool result and the files are recorded. A second part starts without the option and with `CLAUDE_CODE_ACCESSIBILITY=1` and walks `/diff`, `/model` and `/permissions`: the cell of the terminal's cursor after each key is recorded. Verify: the new fixture tests/fixtures/terminal/screen-reader-fields-2.1.358-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given a note, then the approval or the refusal carries it as the decorated prompt's does, and an empty one sends none. Verify: a test at the terminal seam compares the fixture and the tool result.
- [ ] AC3 Given a field, then Ctrl+Backspace and Ctrl+W delete a word, one Ctrl+C clears a field that holds text, and the next one acts as on an empty field, as recorded. Verify: the same test.
- [ ] AC4 Given `RYUZI_ACCESSIBILITY=1`, then the terminal's cursor stands on the selected row of each list that AC1 shows. Without the variable it stays where it is today. Verify: a test at the terminal seam reads the cursor.
- [ ] AC5 The ledger row of R40 cites the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: screen-reader/text-fields.
Touches shared: `reader.rs` and the permission prompt's note.
Out of scope: lists and questions (154) and replies (155).

## Open questions

None.
