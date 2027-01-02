---
id: mods/35
type: story
title: "A mod hears that its pane closes and can keep it open"
status: ready-for-agent
blocked_by: [27]
covers: [R17]
areas: [panes/close]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: A mod hears that its pane closes and can keep it open

## Outcome

A mod hears who closes its pane, may keep it open, and can wait for the answer that the user gives in it. Demo path: run a mod that opens a pane with `wait: true`, press its button, which closes the pane with the value `yes`, and read `yes` in the log.

## Why

`claude-security` brings its pane back from the band after the user closed it. Spec: mods R17 (`ui.close`), the contract of `$.ui.open`.

## Interfaces

Consumes (exists at this ticket's base):
- `$.ui.open`, `$.ui.close` and `$.ui.invalidate` (from 24)
- the element Button and its press (from 27)
Produces (exact, because 41 and 43 build on it):
- the event `ui.close` with its `origin` and `value`, and the answer of `$.ui.open` with `wait`

## Acceptance criteria

- [ ] AC1 Given `ctrl+x x` or a click on `✕`, then `ui.close` arrives with `origin.kind` `person` before the pane goes. Given `$.ui.close`, then it is `plugin`. Given a mod that is switched off, then its panes go and no hook of it runs. Verify: a test at AS2 for the three.
- [ ] AC2 Given a hook that answers without `next`, then the pane stays. With `{ deny: 'unsaved' }` the mod's own `$.ui.close` rejects with that text. Verify: a test at AS2.
- [ ] AC3 Given `$.ui.open({ id, wait: true })`, then it answers when the pane has closed, with `origin` and the `value` of the close, and the time of waiting does not count for the hook. Verify: a test at AS2.
- [ ] AC4 Given `closeOnEscape: true`, then Escape in the pane closes it with the origin `person`, and so does Escape at an empty prompt while nothing runs. Without it, Escape returns to the prompt and the pane stays. Verify: a test at AS2 for the three.
- [ ] AC5 Given `$.ui.close` of an id that is not open, then it does nothing. Given a `value` of more than 100,000 characters or one that is not plain data, then it rejects and the pane stays. Verify: a test at AS5.

## Test seam

AS2 of the root spec for the acts of the user, and AS5 for the calls.

## Edge cases to pin

- A hook of `ui.close` that is skipped lets the pane close.
- A Turn is stopped while a hook of it waits for a pane: the pane closes.
- Escape in a pane while a permission question is open is the question's.

## Scope

Owns: panes/close.
Touches shared: none.
Out of scope: the origin `unload` at a new start of the mod (41).

## Open questions

None.
