---
id: mods/37
type: story
title: "A mod has rows of its own above the prompt"
status: ready-for-agent
blocked_by: [28, 31, 33, 36]
covers: [R17, R28, R32, S4]
areas: [band]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: A mod has rows of its own above the prompt

## Outcome

Each mod that hooks `AbovePrompt` has rows directly above the prompt, and the user can collapse them. Demo path: run a mod that draws one line with a button there, press the button, press `ctrl+x ctrl+a`, and read `▸ plugin panel hidden · ctrl+x ctrl+a or click to show`.

## Why

`claude-security` shows its state there when its pane is closed, with the button that brings the pane back. Spec: mods R28, R32, S4.

## Interfaces

Consumes (exists at this ticket's base):
- the element Input with the props of the contract, and its changes and its submit with the argument of the contract (from 28)
- the redraw of a place after a write to a value that it read, a change of its props or its width, at most 30 times a second (from 31)
- the place of a pane above the prompt, with `placement: 'inline'` (from 33)
- the scrolling of a place, with `scroll.offset` and `scroll.bodyRows` in its props (from 36)
- the end of a mod that Ryuzi switches off, of which the shell is told once (from 14)
- The key contexts `AbovePrompt` and `AbovePromptInput` with their default keys (existing).
Produces (exact, because 40 and 44 build on it):
- the event `ui.render` for the component `AbovePrompt`, and the band that holds the rows of every mod

## Acceptance criteria

- [ ] AC1 Given two mods that each return a tree for `AbovePrompt`, then the band holds the rows of both in the order in which the plugins load, with `[-]` at the right of the first row. Given that no mod returns a tree, then there is no row. Verify: a test at AS2 for both.
- [ ] AC2 Given `ctrl+x ctrl+a` or a click on `[-]`, then the band is one line: `▸ plugin panel hidden · ctrl+x ctrl+a or click to show`, and in the classic screen `▸ plugin panel hidden · ctrl+x ctrl+a to show`. The same key and a click open it, and it stays collapsed until the program ends. `isCollapsed` tells it to the hook. Verify: a test at AS2 for both screens.
- [ ] AC3 Given more rows than the band may take, then its last row is `3 more`, with the right number, and it scrolls. In fullscreen the band and the prompt take at most half of the rows, and `maxRows` and `bodyColumns`, which is the width less 5, tell it to the hook. Verify: a test at AS2 and one at the shell's own seam.
- [ ] AC4 Given a button in the band, then `ctrl+x tab` goes from the prompt into the shown pane, then into the band and then back to the prompt. In the band Tab, Shift+Tab, Left and Right walk, Enter and Space press, and Escape leaves. A band without a button or a field is not visited. Verify: a test at AS2.
- [ ] AC5 Given an Input in the band, then the keys of `AbovePromptInput` edit it, and a space goes into its text. Verify: a test at AS2.
- [ ] AC6 Given `hotkey: '1'` and an empty prompt, then `1` presses the button from the prompt. With a text in the prompt it is a letter. Given two mods with one hotkey, then it presses neither. Verify: a test at AS2 for the three.
- [ ] AC7 Given a permission question or a panel in the prompt's place, then nothing of the band is drawn. Given a mod that is switched off, then its rows go and those of the other mod stay. Verify: a test at AS2 for both.

## Test seam

AS2 of the root spec: the shell on conhost with Ryuzi's own test mods, in fullscreen and in the classic screen.

## Edge cases to pin

- A pane above the prompt stands above the band.
- A screen of 12 rows: the prompt keeps its room.
- The band of a mod that has not drawn yet takes no row.
- `hasSurvey` is always `false`.

## Scope

Owns: band.
Touches shared: the frame of both screens and the contexts of the shell's keys.
Out of scope: the other places near the prompt, which are missing parts.

## Hints (may be stale)

- The box of `/diff` above the prompt, the list and the notice are drawn in `apps/cli/src/adapters/input/tui/view.rs`, and `focused_contexts` in `shell.rs` never gives `AbovePrompt` today.

## Open questions

None.
