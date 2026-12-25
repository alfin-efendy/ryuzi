---
id: f02-terminal-interaction/136
type: story
title: "A command's own colours are drawn"
status: ready-for-agent
blocked_by: [128, 133]
covers: [R6, R13]
areas: [output/own-colours]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 136: A command's own colours are drawn

## Outcome

Output that a command coloured keeps its colours in the transcript. Demo path: run a `!` command that prints a word in red. The word is red in fullscreen and in the classic renderer.

## Why

Ticket 113 removes every control character, and the colours of test runs and diffs go with them. The reference keeps the colours and removes the rest. The risk is high because this opens the filter that protects the terminal. Evidence: the open items of `final-review-additions.md`, sorted on 2026-12-25. Spec: f02-terminal-interaction R6 and R13.

## Interfaces

Consumes:
- The filter in `printable.rs`, and the marks that a reply's rows carry for their colours (existing).
- `tests/fixtures/terminal/control-characters-120x40.json`, whose styles show where the reference keeps SGR 31 (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `own-colours-120x40.json` in `tests/fixtures/terminal/` first, with the cases listed under Edge cases to pin. Verify: the fixture gives the styled cells of each case in both renderers, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given `!` output, a Bash result, the rows of a file change and a reply with SGR 31, then the word is red where `control-characters-120x40.json` has it red, and has no colour of its own where the fixture shows none. Verify: adapter tests compare the styles of the fixture's steps in fullscreen and in the classic renderer.
- [ ] AC3 Given the other attributes, a colour that crosses a wrap or a line end, and a colour that is never reset, then the cells match AC1. No colour leaves the text it came with: the next entry, the draft and the footer keep their own. Verify: adapter tests replay each case.
- [ ] AC4 Only the attributes that AC1 shows are taken over, as marks of cells. No byte of the text's own sequences reaches the terminal, and every rule of ticket 113 still holds. Verify: the table tests of `printable.rs` pass, extended with a sequence that is cut off, one with 100 parameters and one with a colon form, and `a_written_files_clipboard_sequence_never_reaches_the_classic_renderer` passes unchanged.
- [ ] AC5 With `NO_COLOR` the cells match AC1. In the screen-reader mode and in a copy the text has no colours. The width of a row and its wraps do not change. Verify: tests for the four cases.
- [ ] AC6 This ticket changes the terminal test target `terminal_shell_mode`. `terminal_default_renderer`, `terminal_tool_rows`, `terminal_selection`, `terminal_screen_reader`, `terminal_theme` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC7 R6 and R13 in the ledger name the new tests and lose this part of their gaps. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083) and the loopback mock Provider. Keep raw captures outside the repository. The recording runs in true colour, and one case again with `NO_COLOR`.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases as `!` output, and the first also as a Bash result, a file change and a reply:

- Bold, dim, italic, underline, inverse and strikethrough.
- The 8 colours, the 8 bright ones, one of the 256 and one in true colour, each as foreground and background.
- A coloured line wider than the screen, and a colour over three lines.
- A colour that is never reset, followed by another entry.
- Output so long that the transcript folds it, with a colour that starts in the hidden part.

## Scope

Owns: output/own-colours.
Changes most: `text` in `printable.rs`.
Touches shared: `Frame::above_with` in `view.rs`, and `markdown::layout` for a reply.
Out of scope: OSC 8 links in the output, colours in names, descriptions and dialogs, and the status line.

## Hints (may be stale)

`printable::entry` filters every string of an entry before it is laid out, so the colours have to leave the text there as marks. The reference's filter is `Sc` in `chunk-jejvrp4j.js`.

## Open questions

None.
