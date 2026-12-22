---
id: f02-terminal-interaction/106
type: story
title: "Open a URL anywhere on the screen with Ctrl or Alt and a click"
status: ready-for-agent
blocked_by: [102, 104, 105]
covers: [R22]
areas: [screen/url-clicks]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 106: Open a URL anywhere on the screen with Ctrl or Alt and a click

## Outcome

Ctrl or Alt with a click opens a URL wherever the screen shows one: in a prompt, a tool result, a notice, the footer, a dialog or the draft. In VS Code's terminal the shell leaves the link to the terminal. Demo path: let a Bash call print `https://example.invalid/a`, open the result and click the URL with Ctrl held.

## Why

`Frame::reply_link` accepts reply rows only. In VS Code's terminal the terminal follows links itself, so one click can open a link twice. Evidence: findings 7 and 8 of the second final review. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes (exists at this ticket's base):
- One lookup that takes a screen cell and gives the URL under it with its first and last column in that row, or nothing. (from 102)
- With `RYUZI_NO_BROWSER` set, the link opener starts no program and writes nothing to the terminal. (from 104)
- One check of whether the shell runs in VS Code's terminal, from `TERM_PROGRAM=vscode`. (from 105)
- `Links` in `reply_links.rs`, which waits 500 ms before it opens a link, and `Frame::reply_link` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `url-clicks-120x40.json` in `tests/fixtures/terminal/` first. Set `BROWSER` to a stand-in program that only logs its arguments, so that no window opens: `S` in `chunk-hzjkm5a6.js` runs that program with the URL. Click with button 16 (Ctrl) and 8 (Alt). Use the cases listed under Edge cases to pin. Verify: the fixture gives the logged URL or its absence and the screen after each click, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given each case of AC1, then the shell opens the logged URL or opens nothing, after the same delay and once. The trace is the release branch of `handleMouseEvent` in `chunk-jejvrp4j.js`. It opens the target of `getHyperlinkAt` when the click selected nothing, no element took it, and Ctrl or Alt was held. That target is the OSC 8 target of the cell, else the URL that the text shows. `Xx` in `chunk-95501bc6.js` lets a click on a link pass through an openable result. Verify: adapter tests in `apps/cli/src/adapters/input/tui/tests/reply_links.rs` replay AC1 with the stand-in closure and a controlled clock.
- [ ] AC3 Given `TERM_PROGRAM=vscode`, then no click opens a link (`YOr` in `chunk-6tytccr5.js`). The links keep their OSC 8 sequences. Verify: replay those cases of AC1, and compare the frame of `reply-links-120x40.json` with the variable set.
- [ ] AC4 A click on a link in an openable result neither opens nor closes that result, with or without a held key, as AC1 shows. A click with Ctrl or Alt beside a URL acts as it does today. Verify: replay AC1, and test a cell next to the URL.
- [ ] AC5 A `file:///` URL outside a reply goes through the same checks as one in a reply. It comes from the source only (`xdr` in `chunk-hzjkm5a6.js`), because opening it would start the file manager. Verify: an adapter test with a `file:///` URL in a tool result.
- [ ] AC6 This ticket changes the terminal test target `terminal_selection`, where one launch with `RYUZI_NO_BROWSER=1` clicks a URL in an opened result and compares the screen. `terminal_tool_rows`, `terminal_reply_links`, `terminal_footer`, `terminal_questions` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC7 R22 in the ledger names the new tests and loses this part of its gap. The gap keeps Windows Terminal itself, VS Code's terminal and the desktop's own handling of a URL as unmeasured. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083). VS Code's terminal cannot be recorded, so its variable stands for it. No test opens a browser. Keep raw captures outside the repository.

If a recording disagrees with the trace, follow the recording, pin it with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- A URL in a reply, as a Markdown link and as plain text.
- A URL in a submitted prompt, in an opened and in a folded tool result, in `!` output and in a command's result.
- A URL in the draft, in a footer badge, in a permission prompt and in a question.
- A URL that wraps, on both rows.
- A plain click on a URL in a reply and in an opened result.
- A second click within 500 ms.
- A click with a selection shown.
- Three of these cases with `TERM_PROGRAM=vscode`.

## Scope

Owns: screen/url-clicks.
Changes most: `Shell::mouse` in `shell.rs` at the release, after 105.
Touches shared: `Frame::reply_link` in `view.rs` and `reply_links.rs`.
Out of scope: the hover of a link, new OSC 8 links, a `BROWSER` variable for Ryuzi, and terminals that report a Cmd click without a modifier.

## Hints (may be stale)

`Shell::mouse` follows a link only when `fixed` is false. `Frame::pointer_row` returns nothing under a panel.

## Open questions

None.
