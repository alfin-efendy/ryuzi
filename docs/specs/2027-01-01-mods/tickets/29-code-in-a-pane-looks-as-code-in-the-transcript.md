---
id: mods/29
type: story
title: "Code in a pane looks as code in the transcript"
status: ready-for-agent
blocked_by: [24]
covers: [R31]
areas: [panes/code]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: Code in a pane looks as code in the transcript

## Outcome

A mod shows source code or a diff in its pane with the colours that code has in the transcript. Demo path: run a mod that draws `Code` with a Rust function and `startLine: 40`, and see it coloured with its line numbers.

## Why

`code-modernization` shows the code that the user is to sign. Spec: mods R31 (Code), "How the elements look".

## Interfaces

Consumes (exists at this ticket's base):
- the element painter: a tree and a width go in, cells come out (from 24)
- the check of a tree, which names the element, prop or child that makes it invalid (from 24)
- The highlighter of code blocks and the drawing of diffs in the transcript (existing).
Produces (exact, because 43 builds on it):
- the element Code with the props of the contract

## Acceptance criteria

- [ ] AC1 Given `source` with `language`, or with a `path` that tells the language, then its cells have the colours of the same code in the transcript. Without both it has none. Verify: a test at the painter's interface that compares with the transcript's own drawing.
- [ ] AC2 Given `startLine: 40`, then the lines are numbered from 40. Without it there are no numbers. Verify: a test at the painter's interface.
- [ ] AC3 Given `format: 'diff'`, then added and removed lines look as in Ryuzi's diffs. Verify: a test at the painter's interface.
- [ ] AC4 Given `wrap: 'truncate-end'`, then a long line is cut with a mark, and with `wrap: 'wrap'` it goes on in the next row. Verify: a test at the painter's interface.
- [ ] AC5 Given 2,000 lines of code, then a typed letter still appears within 100 ms while the pane is drawn for the first time. Verify: a test at AS2.

## Test seam

The painter's interface, and AS2 of the root spec for AC5.

## Edge cases to pin

- Tabs, CRLF line ends and a last line without an end.
- Highlighting that the user switched off is off here too.

## Scope

Owns: panes/code.
Touches shared: none.
Out of scope: Markdown, which is a missing part until the second spec.

## Open questions

None.
