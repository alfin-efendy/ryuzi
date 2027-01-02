---
id: mods/31
type: story
title: "A pane follows its state and its width"
status: ready-for-agent
blocked_by: [16, 20, 24]
covers: [R33]
areas: [panes/redraw]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: A pane follows its state and its width

## Outcome

A pane is drawn again when a value changes that it read, when its width changes or when its props change, and never more than 30 times a second. Demo path: run a mod that draws a count from `$.state` and raises it each second, and watch it change without a call of `$.ui.invalidate`.

## Why

Both published mods draw from `$.state` and never say when. Spec: mods R33.

## Interfaces

Consumes (exists at this ticket's base):
- `$.state` with `get` and `set`, whose values are held outside the mod's own runtime, each with a version (from 20)
- `$.clock` with `now`, `sleep`, `after` and `every`, and the globals `setTimeout`, `setInterval`, `clearTimeout` and `clearInterval` (from 16)
- the event `ui.render` for the component `Pane`, and `$.ui.resolve(e)` with the elements that Ryuzi has (from 24)
Produces (exact, because 37, 38 and 44 build on it):
- the redraw of a place after a write to a value that it read, a change of its props or its width, at most 30 times a second

## Acceptance criteria

- [ ] AC1 Given a pane that read a value of `$.state`, by `get` or by `read` of the library, then a write to it draws the pane again. A write to another value does not run its hook. Verify: a test at AS2 that counts the hook's runs.
- [ ] AC2 Given 300 writes in one second, then the hook runs at most 30 times, and the last drawing has the last value. Verify: a test at the host's interface with a clock of its own.
- [ ] AC3 Given a terminal that becomes wider, then the hook runs with the new `bodyColumns`. Given one that changes only its height, then the hook does not run. Verify: a test at AS2.
- [ ] AC4 Given that the user goes into the pane, that a dialog opens over the prompt, that the transcript is scrolled back, or that an agent's view opens, then the hook runs with `isFocused`, `isPromptCovered`, `view.isScrolledBack` or `view.agentId` changed. Verify: a test at AS2 for each.
- [ ] AC5 Given a `$.state.set` inside a `ui.render` hook, then it rejects and its message says why. Verify: a test at AS5.
- [ ] AC6 Given an idle pane, then neither the mod's thread nor the shell uses processor time for it over 2 seconds. Verify: a test that reads the processor time of both.

## Test seam

AS2 of the root spec for the screen, AS5 for the rejection, and the host's interface for the rate.

## Edge cases to pin

- A hook that reads a value on one path only: the next drawing follows what it read last.
- A `ui.render` hook whose calls on `$` wait longer than 30 seconds is skipped.
- A write from an `onPress` is seen in the next drawing.

## Scope

Owns: panes/redraw.
Touches shared: the loop of the shell that decides when to draw.
Out of scope: the props of the band (37) and the hint line (38).

## Open questions

None.
