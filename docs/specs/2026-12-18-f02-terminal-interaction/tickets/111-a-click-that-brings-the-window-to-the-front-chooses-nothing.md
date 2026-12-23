---
id: f02-terminal-interaction/111
type: story
title: "A click that brings the window to the front chooses nothing"
status: ready-for-agent
blocked_by: []
covers: [R22, R65]
areas: [screen/window-activation-clicks]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 111: A click that brings the window to the front chooses nothing

## Outcome

The click that brings the terminal window to the front no longer answers a prompt, opens a link or starts a double-click. The next click acts as usual. Demo path: let a Permission prompt wait, work in another window, then click the option `Yes` to come back. The prompt still waits. Click `Yes` again and the tool runs.

## Why

A person who returns to the window by clicking can approve a tool call without meaning to. The reference ignores such a press; Ryuzi treats it as an ordinary click. In the same path, a click that a prompt ignores because it came too early must not count as the first half of a double-click. Evidence: findings 1 and 7 of the spec verdict in the third final review. Spec: f02-terminal-interaction R22 and R65.

## Interfaces

Consumes:
- `Shell::mouse` in `shell.rs`, the click count in `selection.rs` and `click_option` in `conversation/clicks.rs` (existing).
- `Read.at` in `terminal/reading.rs`, the time at which the shell read an input (existing).

Produces:
- A press carries whether it brought the window to the front. (for 112)
- A click on an option reports whether the option took it, ignored it as stray or was not there. (for 112)

## Acceptance criteria

- [ ] AC1 Record `window-activation-clicks-120x40.json` in `tests/fixtures/terminal/` first, with the cases listed under Edge cases to pin. A `raw` step of the capture tool sends the focus reports `\x1b[O` and `\x1b[I`. Verify: the fixture gives the screen and the requests after each click, with build 2.1.337, the evidence id and the inputs. If the console host does not pass a focus report on to the program, the fixture's `coverage` says so and the cases are built from the trace in AC2.
- [ ] AC2 Given the window lost the focus and got it back, when the first press comes less than 400 ms after the focus returned, then the press brought the window to the front. A key or an earlier press uses this up, so only the first press can be one. A focus report without an earlier loss counts only when no input came in the last 400 ms. The trace is `noteFocusReport`, `consumeWindowActivationLatch` and `handleMouseEvent` in `chunk-jejvrp4j.js` (`Tx` is 400). Verify: unit tests with a controlled clock at 399 ms and 400 ms. Others put a key or a second press in between, or send a focus report after recent input.
- [ ] AC3 The shell learns of a focus change from both input paths: the sequences `\x1b[I` and `\x1b[O`, and the focus record of the Windows console if the shell receives one. A focus report still types nothing and draws nothing. Verify: unit tests of the parser in `keys.rs` and of the Windows reader in `terminal/reader.rs`. The fixture of AC1 states which path the console host used.
- [ ] AC4 Given a press that brought the window to the front, then it chooses no option in a prompt or a question, opens no link and does not count towards a double-click. A drag that starts with it still selects text. Verify: adapter tests replay AC1 for a Permission prompt, a question, a link and a drag.
- [ ] AC5 Such a press on an openable result still opens it, and one in the draft still moves the cursor. The trace has no check at either place (`Xx` in `chunk-95501bc6.js`, `O1` in `chunk-7efwbsvy.js`). Verify: adapter tests replay these two cases of AC1.
- [ ] AC6 Given a click that a prompt ignored as stray or as a repeat, when a second click comes within 500 ms, then it is a first click: it chooses the option and selects no word. The release branch of `handleMouseEvent` resets the click count after `dispatchMouseClick` returns `"stray"` or `"repeat"`. Verify: an adapter test clicks an option before its 300 ms have passed, clicks again and compares the screen with AC1.
- [ ] AC7 This ticket changes the terminal test target `terminal_selection`, where one launch replays the Permission prompt case. `terminal_questions`, `terminal_screen_reader`, `terminal_default_renderer`, `terminal_composer`, `terminal_scrolling`, `terminal_tool_rows` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC8 R22 and R65 in the ledger name the new tests and lose the gaps about the activating click and the stray click. They keep as unmeasured whether Windows Terminal passes on the click that activates its window. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083), raw SGR mouse reports and the loopback mock Provider. Keep raw captures outside the repository. Adapter tests use a controlled clock.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases, each after `\x1b[O` and `\x1b[I`:

- A press on an option of a Permission prompt within 400 ms, and one after 400 ms.
- A second press on the same option within 400 ms of the focus report.
- A click on an option of a question within 400 ms.
- A Ctrl+click on a URL in a reply within 400 ms.
- A click on an openable result and a click in the draft within 400 ms.
- A double-click on a word whose first click comes within 400 ms.
- A drag over a reply that starts within 400 ms.

One case needs no focus report: a click on an option before its 300 ms have passed, with a second click within 500 ms.

## Scope

Owns: screen/window-activation-clicks.
Changes most: `Shell::mouse` in `shell.rs`.
Touches shared: `keys.rs`, `terminal/reader.rs`, `terminal/reading.rs`, `selection.rs` and `click_option` in `conversation/clicks.rs`.
Out of scope: a URL in an option's label (112), what the shell does with the focus apart from clicks, and Windows Terminal.

## Hints (may be stale)

The test `the_sequences_the_console_host_sends` in `keys.rs` expects `\x1b[I\x1b[O` to parse to nothing. The Windows reader handles key, mouse and buffer-size records and drops every other kind. `terminal/mode/tests.rs` holds two prompt reads with `\x1b[I`.

## Open questions

None.
