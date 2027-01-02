---
id: mods/27
type: story
title: "The user presses buttons in a pane"
status: ready-for-agent
blocked_by: [26]
covers: [R31, R32, S1]
areas: [panes/buttons]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: The user presses buttons in a pane

## Outcome

The user goes into a pane with `ctrl+x tab` or a click, walks its buttons with Tab, presses one with Enter or the mouse and goes back with Escape. Demo path: run a mod with two buttons that count their presses, press each, and see the counts change.

## Why

A pane that the user cannot use is only a picture. Spec: mods R32, R31 (Button), S1 (keys), "How the elements look".

## Interfaces

Consumes (exists at this ticket's base):
- the theme keys and every other form of a colour of the contract, in the colours of Ryuzi's theme (from 26)
- the last valid tree of a place, which the shell draws without waiting for the mod (from 24)
- The key contexts `Pane` and `PaneField` with their default keys, and `keybindings.json` (existing).
Produces (exact, because 28, 32 and 35 to 38 build on it):
- the element Button with the props of the contract except `hover`, and its press with the argument of the contract
- the focus of a place: the ring of its buttons and fields, and the keys that enter and leave it

## Acceptance criteria

- [ ] AC1 Given a pane with three buttons, then `ctrl+x tab` and a click in it go into it. Tab and Shift+Tab walk the three in the order of the tree and around. Enter and a click press, and Escape returns to the prompt. `isFocused` is `true` while the user is in it. Verify: a test at AS2.
- [ ] AC2 Given the props `label`, children, `hotkey`, `plain`, `dimColor` and `variant`, then the button looks as the table "How the elements look" says, and inverse with the focus. Verify: a test at the painter's interface for each.
- [ ] AC3 Given `onPress`, then it runs in the mod with `plugin`, `element`, `component: 'Pane'`, `requestId` and `surface`. After a redraw the handler of the newest tree runs, and the focus stays on the button with the same key. Verify: a test at AS2 with a button whose place in the tree changes.
- [ ] AC4 Given `hotkey: 'm'`, then `m` presses the button while the pane has the focus and is an ordinary letter in the prompt. Given two buttons of one mod with one hotkey, then the later one has it. Given a hotkey that the contract does not allow, then the tree is invalid. Verify: a test at AS2.
- [ ] AC5 Given `action: 'pane:close'`, then the chord that `keybindings.json` gives that action presses the button from the prompt too. An unknown action makes the tree invalid. Verify: a test at AS2 with a chord of the user's own.
- [ ] AC6 Given `autoFocus` on the second button, then the focus starts there. Given `$.ui.open` with `focus: true`, then the pane has the keys when the prompt had them and was empty, and not when it held a text or a dialog was open. Verify: a test at AS2 for the three.
- [ ] AC7 Given a handler that throws, then the debug log names the plugin and the error, and the pane stays usable. A press while the mod is busy waits and runs afterwards. Verify: a test at AS5 and one at AS2.

## Test seam

AS2 of the root spec for keys and mouse, and the painter's interface for the looks.

## Edge cases to pin

- A button that goes while it has the focus: the next one in the ring has it.
- A double click presses twice, and a drag over a button presses nothing.
- The classic screen has no mouse, and the keys do the work.
- `role: 'dismiss'` is taken and changes nothing.

## Scope

Owns: panes/buttons.
Touches shared: the contexts of the shell's keys and its mouse.
Out of scope: Input (28), scrolling and `hover` (36), and the band (37).

## Open questions

None.
