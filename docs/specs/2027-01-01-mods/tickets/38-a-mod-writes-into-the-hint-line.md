---
id: mods/38
type: story
title: "A mod writes into the hint line under the prompt"
status: ready-for-agent
blocked_by: [27, 31]
covers: [R17, R29]
areas: [hint-line]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: A mod writes into the hint line under the prompt

## Outcome

A mod changes the hint line, adds a text to its end or draws its own. Demo path: run a mod that returns `next({ ...e, props: { ...e.props, tail: 'next: verify billing' } })`, and read `? for shortcuts · next: verify billing` in the footer.

## Why

`code-modernization` says there what comes next. Spec: mods R29, and the hint line under S5.

## Interfaces

Consumes (exists at this ticket's base):
- the element Button and its press (from 27)
- the redraw of a place after a write to a value that it read, a change of its props or its width, at most 30 times a second (from 31)
- The footer of the shell (existing).
Produces (exact, because 40 and 43 build on it):
- the event `ui.render` for the component `PromptHint`

## Acceptance criteria

- [ ] AC1 Given a hook that passes on another `hint`, then the line shows it. Given a `tail`, then it stands dim at the line's end after ` · `. Given a tree, then the line is that tree. Verify: a test at AS2 for the three.
- [ ] AC2 Given two mods that each add a `tail`, then the outermost one decides what is shown, and it gets the other's `tail` in the answer's props when it passes them on. Verify: a test at AS2.
- [ ] AC3 Given a typed draft, the shell mode `!` and a running Turn, then the hook gets `isDraft`, `isShellMode` and `isWorking`, and `hint` is the line that Ryuzi has for it. Verify: a test at AS2 with a mod that draws its props.
- [ ] AC4 Given a Button in the tree, then a click and its `action` press it with `component: 'PromptHint'`, and neither `ctrl+x tab` nor Tab goes into the line. Verify: a test at AS2.
- [ ] AC5 Given a tree of two lines, or a hook that loops, then the footer keeps its height and the line is the last valid one, or Ryuzi's own before that. Verify: a test at AS2.

## Test seam

AS2 of the root spec.

## Edge cases to pin

- A line wider than the screen is cut, and the permission mode at its start stays when the mod gives only a `tail`.
- A status line of the user's own and the hint line do not move each other.

## Scope

Owns: hint-line.
Touches shared: the footer.
Out of scope: the mode at the start of the footer, and the status line, which are missing parts.

## Open questions

None.
