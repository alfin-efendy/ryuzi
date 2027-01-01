---
id: f02-terminal-interaction/163
type: story
title: "Thumbnails, the hand pointer and the system's reduce motion on macOS and Linux"
status: draft
blocked_by: []
covers: [R92, R93, R94]
areas: [terminal/further-platforms]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 163: Thumbnails, the hand pointer and the system's reduce motion on macOS and Linux

## Outcome

On macOS and Linux a sent picture shows as a thumbnail where the terminal draws pictures, the pointer is a hand over buttons and links, and the animations rest when the system asks for it. Demo path: none until the further platforms phase begins.

## Why

These changes concern terminals and systems that the first release does not serve (product-parity/D7, product-parity/D16). They are held here so that the phase finds them. Spec: f02-terminal-interaction R92, R93, R94.

- 2.1.353 and 2.1.354: thumbnails in the fullscreen transcript in Ghostty, kitty and iTerm2 3.7.9 and later, not in tmux and not on third-party Providers, which Ryuzi does not copy (ADR 0106); a click enlarges; `CLAUDE_CODE_IMAGE_THUMBNAILS=0` turns them off.
- 2.1.353: a hand pointer over buttons and links in Ghostty, kitty and foot.
- 2.1.353 and 2.1.354: most animations rest when the Mac's Reduce Motion or GNOME's reduce motion is on; the setting of `/config` brings them back.
- 2.1.352: the wheel's acceleration is off by default in Terminal.app, Ghostty and Rex (R21).
- 2.1.353: washed-out colours in WSL sessions that were started from Windows Terminal (R5).
- 2.1.353: in urxvt, mouse moves scrolled the fullscreen transcript after the wheel was turned (R22).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given a machine of the platform and the named terminal, when each change is recorded on the reference build of that platform, then Ryuzi does the same there, for every Provider, with its own names for the variables. Verify: waits for the further platforms phase, which restates this criterion for each terminal.

## Test seam

No test: a placeholder that holds the deferred rows until the phase begins.

## Scope

Owns: terminal/further-platforms.
Touches shared: none.
Out of scope: everything that the first release on Windows serves.

## Open questions

- The further platforms phase has not begun (product-parity/D16). This story is split by terminal, and its criteria restated, when it does.
