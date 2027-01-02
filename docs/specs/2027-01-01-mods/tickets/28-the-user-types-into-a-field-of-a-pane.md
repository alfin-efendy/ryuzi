---
id: mods/28
type: story
title: "The user types into a field of a pane"
status: ready-for-agent
blocked_by: [27]
covers: [R31, R32]
areas: [panes/inputs]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: The user types into a field of a pane

## Outcome

The user types into an Input of a pane, and the mod gets each change and the submitted text. Demo path: run a mod with an Input, type `abc`, press Enter, and see the mod draw `abc`.

## Why

`code-modernization` asks for a note with a signature. Spec: mods R31 (Input), R32.

## Interfaces

Consumes (exists at this ticket's base):
- the focus of a place, with its ring of buttons and fields (from 27)
Produces (exact, because 37 and 40 build on it):
- the element Input with the props of the contract, and its changes and its submit with the argument of the contract

## Acceptance criteria

- [ ] AC1 Given an Input with `label`, `placeholder` and `value`, then the row has the label and then the text, or the placeholder dim when there is no text. Verify: a test at the painter's interface.
- [ ] AC2 Given a typed letter, then it stands in the field at once, also while the mod is busy, and `onInput(value, e)` gets the new text with `kind: 'change'`. Verify: a test at AS2 with a mod that waits.
- [ ] AC3 Given Enter, then `onSubmit(value, e)` runs with `kind: 'submit'`. Tab goes to the next button or field, and Escape returns to the prompt. Verify: a test at AS2.
- [ ] AC4 Given a redraw with another `value` than the one that the user typed, then the field takes the mod's value. Given one with the same `value` as before, then the typed text stays. Verify: a test at AS2.
- [ ] AC5 Given `rows: 3`, then the field has three lines. Given the recording of the same mod in the reference build 2.1.358, then `submitLabel` stands where that screen has it. Verify: a test that compares the fixture.

## Test seam

AS2 of the root spec for typing, and the painter's interface for the looks.

## Edge cases to pin

- A paste of several lines into a field of one row.
- Values of all Inputs together over 100,000 characters make the tree invalid.
- Keys such as Left, Home and Backspace edit the field as they edit the prompt.

## Scope

Owns: panes/inputs.
Touches shared: none.
Out of scope: an Input in the band (37).

## Open questions

None.
