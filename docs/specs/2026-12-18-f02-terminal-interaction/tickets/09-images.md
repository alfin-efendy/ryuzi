---
id: f02-terminal-interaction/09
type: story
title: "Images are pasted into the draft and drawn inline"
status: draft
blocked_by: [03]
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

The image-paste key reads an image from the clipboard as an attachment of the draft, the attachments row is browsed and edited with the arrow keys, Backspace and Delete, and images are drawn inline in a terminal that supports them, which the image variable forces. Demo path: press Alt+V with an image on the clipboard (Windows), see the attachment, move over it with Left and Right and remove it with Backspace.

## Why

R34 is unmeasured: nothing records inline images, and Ryuzi draws none. R43 is unmeasured: nothing records image paste or the attachments row, and Ryuzi has neither. Spec: f02-terminal-interaction R34, R43.

On Windows and WSL the reference binds `chat:imagePaste` to `alt+v`, and on WSL also to `ctrl+v` (chunk-z0vtgbmd.js `h`, `m`). The spec text says Ctrl+V. The source decides. With no image on the clipboard the reference shows a notice with the key as bound (chunk-7efwbsvy.js: `no image in clipboard · alt+v to paste images`, row-1 hint `no image in clipboard`, 1000 ms) and falls back to pasting the clipboard text. On Windows it reads the clipboard by starting `powershell -NoProfile -NonInteractive -Sta -Command ...` and saving the image to a temporary `clipboard.png` (chunk-5kd81x6n.js).

## Interfaces

Consumes (exists at this ticket's base):
- The action table with `chat:imagePaste` and the Attachments context (`attachments:next`, `attachments:previous`, `attachments:remove`, `attachments:exit`) and the way to attach an effect to an action (from 03).
- The paste placeholder and the draft's pasted contents (existing).
Produces (exact, because no other ticket builds on it):
- The effect of `chat:imagePaste` and of the Attachments actions, and the inline image drawing behind the image variable `RYUZI_FORCE_TERMINAL_IMAGES` (ADR 0004 for the name, chunk-cj49k6cx.js for the reference's `CLAUDE_CODE_FORCE_TERMINAL_IMAGES`).

## Acceptance criteria

- [ ] AC1 The reference's image paste is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`, at 120x40. The clipboard is read through a stand-in `powershell.exe` that the harness seeds first on the launch's PATH. The stand-in saves a fixed PNG to the path its `-Command` text names, or exits with code 2 for the no-image case. No real clipboard is read and nothing starts the system PowerShell. The recording covers: Alt+V with an image and the attachments row that follows; Left, Right, Backspace and Delete on that row; Esc and Down out of it; Alt+V with no image; and the send of a draft with the attachment (the request's image block). Verify: manual: the fixture exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R43: Given the AC1 stand-in and the recorded keys, then the draft rows, the attachments row, the notice text and the drawn cursor after each key are those of the AC1 fixture, and the request that carries the attachment has the image block as the fixture records. Verify: AS2 test against the AC1 fixture at 120x40, with the same stand-in on PATH.
- [ ] AC3 R43: Given a Windows launch, then `chat:imagePaste` is bound to `alt+v` and the notice names `alt+v`. Verify: unit test of the table's entry and the notice text.
- [ ] AC4 The ledger row of R43 in `ledger.md` has the state `delivered`, names the new tests as proof and has no gap, and `index.md` is regenerated. Verify: read the row; `make docs-check` prints no failure; `make docs-index` leaves no change.

AC for R34 is not written: see the open questions.

## Test seam

AS2 of the root spec on conhost under `tools/conpty-capture/` (ADR 0001), at 120x40. The shell the clipboard read starts is the stand-in, so the test starts no system shell and touches no real clipboard. Request bodies are observed at the mock Provider.

## Edge cases to pin

- An image larger than the reference's limit is resized or refused as the recording shows. Not yet recorded.
- Paste with no image and text on the clipboard puts the text in the draft.

## Scope

Owns: terminal/images.
Touches shared: none.
Out of scope: The clipboard commands (F13). The terminal identity that chooses image support by default (ticket 37).

## Hints (may be stale)

The reference reads the clipboard in chunk-5kd81x6n.js, and the capability check for kitty graphics in chunk-cj49k6cx.js. The harness's `raw.vt` holds the byte-exact output.

## Open questions

- Which images the reference draws inline, and whether the pseudo console passes the kitty graphics sequence to the harness. The code shows that the image variable settles the kitty graphics capability, and that the reference's inline images include its own mascot above progress bars (chunk-ysk8xgv5.js: `Clawd shows as text in this terminal, only above progress bars`), which is product identity (ADR 0003). No recording shows either, and conhost may not pass the sequence to `raw.vt`. Recommended: try the recording first, and if the sequence does not reach `raw.vt`, change R34 to a deferred row by a spec change.
