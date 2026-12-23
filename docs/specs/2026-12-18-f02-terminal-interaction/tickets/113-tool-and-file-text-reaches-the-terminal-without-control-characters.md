---
id: f02-terminal-interaction/113
type: story
title: "Tool and file text reaches the terminal without control characters"
status: ready-for-agent
blocked_by: []
covers: [R6, R40]
areas: [output/control-characters]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 113: Tool and file text reaches the terminal without control characters

## Outcome

Text from a file, a command or the model can no longer control the terminal. Demo path: in the classic renderer, let the model write a file that holds an OSC 52 clipboard sequence. The change appears in the transcript, and the clipboard keeps what it held.

## Why

The classic renderer and screen-reader mode print change rows and `!` output as they are. A file with an OSC 52 sequence can then replace the clipboard when its change is shown, and other sequences can move the cursor or hide text. The reference removes these characters. Evidence: finding 2 of the spec verdict in the third final review. Spec: f02-terminal-interaction R6 and R40.

## Interfaces

Consumes:
- `rewrite_inline` for the classic renderer, `Writer::render` for screen-reader mode, and the row builders `shown_lines`, `diff_rows`, `content_rows` and `written_rows` (existing).

Produces:
- Text from outside the shell passes one filter before the shell adds its own colours and links. (for 115)

## Acceptance criteria

- [ ] AC1 Record `control-characters-120x40.json` in `tests/fixtures/terminal/` first, with the bytes and places listed under Edge cases to pin. Verify: the fixture gives the visible cells and the raw bytes sent for each case in fullscreen, in the classic renderer and with `--ax-screen-reader`, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given text with the bytes of AC1, when screen-reader mode reads it, then the output matches AC1. In the trace, `Sc` in `chunk-jejvrp4j.js` removes whole escape sequences, then every C0 character except tab and line feed, DEL and the C1 characters. It replaces U+061C, U+202A to U+202E and U+2066 to U+2069 with U+FFFD. Verify: a table test of the filter with each of these, and a test of `Writer::render` that finds none of them in its bytes.
- [ ] AC3 Given the same text in the classic renderer, then the cells match AC1 and none of the text's control characters reaches the terminal. The trace gives U+FFFD for the direction marks (`nh` in `chunk-aesextkh.js`) and tab stops of 8 columns (`pSr`). A native part of the reference handles the rest, so AC1 decides it. Verify: a test of `rewrite_inline` for `!` output, a file change, a written file, a permission preview, a tool's error and a reply.
- [ ] AC4 The filter runs on the text before the shell adds its own SGR and OSC 8 sequences, so replies, links and highlighted code keep theirs. Verify: the classic and reader frames of the existing fixtures stay the same.
- [ ] AC5 Every kind of entry in the transcript passes the filter, whether the text came from the model, a tool, a file, a command, a Hook or another Session. Text that a tool result already writes visibly, such as `\u{1b}`, keeps that form unless AC1 shows another. Verify: one test builds an entry of each kind with ESC, an OSC 52 sequence, a C1 character and a direction mark, and searches the output of both writers.
- [ ] AC6 Fullscreen shows the same text without control characters and copies none of them. Verify: a test pins its cells for ESC, OSC 52 and a direction mark against AC1, and the text of a copy over them.
- [ ] AC7 The consent panels that show control characters visibly on purpose keep doing so. Verify: their existing tests pass unchanged.
- [ ] AC8 This ticket changes the terminal test targets `terminal_default_renderer` and `terminal_screen_reader`. In each, one launch writes a file with an OSC 52 sequence and finds no such sequence from the file in the output. `terminal_tool_rows`, `terminal_shell_mode`, `terminal_sessions`, `terminal_questions`, `terminal_selection`, `terminal_theme`, `terminal_composer` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC9 R6 and R40 in the ledger name the new tests and lose the gap about control characters. If AC1 shows that the reference colours a command's output from its SGR sequences, R6 names that as a gap. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository. The console host acts on some sequences itself, so the tests of AC2 and AC3 read the bytes that the shell writes.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these bytes: an OSC 52 sequence, a cursor movement, an SGR colour, a lone ESC, BEL, backspace, a carriage return in a line, a tab, DEL, a C1 character, U+202E and U+2066.

It records them at these places:

- The output of `!`, with exit code 0 and another code.
- The result of a Bash call, folded and with Ctrl+O.
- An Edit and a Write of a file that holds them, with the Permission prompt before it.
- A reply, and a tool's error.

The OSC 52 sequence carries a harmless marker text, because it can reach the clipboard of the computer that records.

## Scope

Owns: output/control-characters.
Changes most: the row builders that feed `rewrite_inline`.
Touches shared: `shown_lines` in `conversation/user_shell.rs`, `diff_rows`, `content_rows` and `written_rows` in `conversation/permission_rows.rs`, and `reader.rs`.
Out of scope: colours from a command's own SGR sequences, the text sent to the Provider, and the terminal title.

## Hints (may be stale)

Bash and Grep results already pass `web_permission_text` (`permission_rows.rs`, about line 370), which writes an escape visibly. The paths found without a filter are `!` output and change rows. Do not filter the finished rows in `rewrite_inline`: they already hold the shell's own SGR and OSC 8 sequences. `Sc` serves the reference's reader only.

## Open questions

None.
