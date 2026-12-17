---
id: f02-terminal-interaction/09
type: story
title: "Images are pasted into the draft and drawn inline"
status: ready-for-agent
blocked_by: []
covers: [R34, R43]
areas: [terminal/images]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: Images are pasted into the draft and drawn inline

## Outcome

Images are drawn inline in terminals that support them, and the image variable forces it. Ctrl+V pastes an image from the clipboard as an attachment, and the attachments row is browsed and edited with the arrow keys, Backspace and Delete. Demo path: Press Ctrl+V with an image on the clipboard, browse the attachments row, and see an image drawn inline in a terminal that supports it.

## Why

R34 is unmeasured: nothing records inline images, and Ryuzi draws none. R43 is unmeasured: nothing records image paste or the attachments row, and Ryuzi has neither. Spec: f02-terminal-interaction R34, R43.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R34, R43 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R34: Images are drawn inline in terminals that support them, and the image variable forces it. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 R43: Ctrl+V pastes an image from the clipboard as an attachment, and the attachments row is browsed and edited with the arrow keys, Backspace and Delete. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R34, R43 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: terminal/images.
Touches shared: none.
Out of scope: The clipboard commands (F13).

## Hints (may be stale)

This ticket works without ticket 37: the image variable forces inline images. Ticket 37 later identifies the terminal, which chooses the image support by default.

## Open questions

None.
