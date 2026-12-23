---
id: f02-terminal-interaction/105
type: story
title: "Paste the clipboard or clear a selection with a right click"
status: ready-for-agent
blocked_by: [98]
covers: [R22]
areas: [screen/right-click]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 105: Paste the clipboard or clear a selection with a right click

## Outcome

In the fullscreen renderer a right click pastes the clipboard's text into the draft. When a selection is shown, the right click clears it and pastes nothing. Demo path: copy a word elsewhere, right-click in the shell and see it in the draft. Then select text and right-click again.

## Why

The shell turns on mouse reports, so the terminal no longer pastes on a right click, and `keys.rs` drops the report. Evidence: finding 7 of the second final review. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes (exists at this ticket's base):
- A selection knows whether its anchor is inside the transcript's scroll box. (from 98)
- `Mouse` and `MouseAction` in `keys.rs`, `Shell::mouse`, the text read of `clipboard::read` in `crates/ryuzi-engine/src/adapters/output/clipboard.rs`, and `Input::Paste` (existing).
- `tools/clipboard-stand-in` with `CLIPBOARD_STAND_IN=text=<words>` (existing).

Produces (exact, because 106 builds on it):
- One check of whether the shell runs in VS Code's terminal, from `TERM_PROGRAM=vscode`.

## Acceptance criteria

- [ ] AC1 Record `right-click-120x40.json` in `tests/fixtures/terminal/` first with the clipboard stand-in and raw SGR reports of button 2. Use the cases listed under Edge cases to pin. Verify: the fixture gives the draft, the cursor, the inverse cells, the notice row and the stand-in's log per step, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given no selection, when the right button is pressed and released within one cell, then the clipboard's text enters the focused input as a paste does, as in AC1. The trace is `pasteOnButtonRelease` in `chunk-jejvrp4j.js`: it acts at the release, on Windows, WSL and Linux. `sGt` in `chunk-g2fmx5fx.js` reads text only and nothing in an SSH session. Verify: replay AC1 in `terminal_selection`. Unit-test a release two cells away and an empty clipboard.
- [ ] AC3 Given a selection, then the right click clears it, copies nothing, pastes nothing and leaves the draft as it was. Verify: replay that case of AC1 with `copyOnSelect` true and `false` and compare the stand-in's log.
- [ ] AC4 Given `TERM_PROGRAM=vscode`, then a right click pastes nothing and still clears a selection (`Cx` in `chunk-jejvrp4j.js`, `iW` in `chunk-wpqpmtpn.js`). Verify: replay those cases of AC1.
- [ ] AC5 The left button's clicks, drags and double clicks stay as recorded, also with a right click between them. With `RYUZI_DISABLE_MOUSE` or `RYUZI_DISABLE_MOUSE_CLICKS` follow AC1. Verify: the existing replays of `terminal_selection` and `terminal_tool_rows` pass. An adapter test puts a right click between the two presses of a double click.
- [ ] AC6 This ticket changes the terminal test target `terminal_selection`. `terminal_tool_rows`, `terminal_composer`, `terminal_questions`, `terminal_images` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC7 R22 in the ledger names the new tests and loses this part of its gap. The gap keeps what is not measured: Windows Terminal itself, VS Code's terminal, and a terminal that only its XTVERSION answer names as `xterm.js`, which Ryuzi does not query (R21). The ticket cell names the next open ticket of the row. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083). The stand-in answers the clipboard read, so no real clipboard is read. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- A click on the draft, the transcript and the footer.
- A click with text in the draft and the cursor inside it.
- A clipboard text of several lines, one over the paste threshold, and an empty clipboard.
- A click with a selection shown.
- A release one cell away from the press, and one two cells away.
- A click with a question's Other input open, and one with a permission prompt open.
- A click during a Turn.
- A click with `TERM_PROGRAM=vscode`, with and without a selection.
- A click with each of the two mouse variables set, and one in classic.

## Scope

Owns: screen/right-click.
Changes most: `Shell::mouse` in `shell.rs`, after 98.
Touches shared: the SGR branch of the parser in `keys.rs`, `Mouse` and `clipboard.rs`, which gets a read of the text alone.
Out of scope: the middle button of Linux, an image in the clipboard, and a paste over a selection of the draft.

## Hints (may be stale)

`Shell::paste_image` already turns clipboard text into `Input::Paste`. It reads an image first, which a right click does not. `wheel.rs` reads `TERM_PROGRAM` for its own rule.

## Open questions

None.
