---
id: f02-terminal-interaction/83
type: story
title: "Read questions and grouped calls in screen-reader mode"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [screen/reader-questions-and-groups]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 83: Read questions and grouped calls in screen-reader mode

## Outcome

Demo path: Start with `--ax-screen-reader`, type a choice, then press Enter. Read the flat question title and compare the summaries of reads, searches and ordinary Bash calls.

## Why

Numbered panels share a prefix and only some buffer digits. Successful groups with detail all expand. The existing recording shows a permission prompt and one successful Bash call. Spec: f02-terminal-interaction R40.

## Interfaces

Consumes (exists at this ticket's base):
- The flat writer, Collect dialog, grouped tool rows, `screen-reader-120x40.json` `launches` (flag) and `grouped-bash-120x40.json` `expected.groups`.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `screen-reader-questions-and-groups-120x40.json` first under `--ax-screen-reader`. Use the mock Provider for AskUserQuestion, a permission prompt and a plan. After each prompt is drawn type 1, Backspace, 1 and Enter separately. Try Esc and a digit in Other in fresh questions. Run the tool cases in AC4 and AC5. Keep each trial to the rows and requests that distinguish the cases. Verify: capture flat rows, native cursor, output order and requests before and after each input or result. Establish exact mixed-failure wording and group boundaries. For a prompt or group the harness cannot reach, trace the symbols below before editing.
- [ ] AC2 Give each panel its recorded title. `chunk-7efwbsvy.js` `Hde` and the review heading use `O$e` without a prefix. In `chunk-9z2md7fs.js` `Vl` defaults to `Permission Required:` unless suppressed. Verify: compare question, review, permission and plan rows with AC1. Check the plan call in `mKt` and test the suppressed prefix separately.
- [ ] AC3 Buffer digits for Collect choices until Enter as `chunk-yvcsrpsf.js` `L$e` does through `chunk-mj5w9p1s.js` `bt`. Keep free text distinct. Verify: compare AC1, including no answer on the first digit. Test erasure, cancellation, a fresh page, pre-draw input and the ordinary decorated dialog as a control.
- [ ] AC4 Compare consecutive reads, searches and a successful read followed by a failed read of a missing file. Include `cat sample.txt` and `grep needle sample.txt` from ticket 76. `chunk-xghz0rbr.js` `Daa` and `SCe` retain collapsible reads and searches. `chunk-d6s07s7y.js` `dR` adds a failure count to a finished group. Verify: replay AC1 for the counts and the position of any `1 failed` text. Test a group with missing detail and check each result still reaches the Provider.
- [ ] AC5 Compare two ordinary Bash calls, a separate failed Bash call and a mixture with reads. `chunk-74vjqhew.js` `Vm` disables fullscreen through `chunk-2h7h8xbz.js` `gm` for this mode. `SCe` gates ordinary Bash grouping on `gm`. `chunk-cmp2kfjv.js` `Ipe` labels a non-neutral error `tool error:`. Verify: compare each separate call and failure with AC1 and keep the flag launch’s `mkdir made` output and decorated grouping intact.
- [ ] AC6 Run the shared terminal cases alongside the new comparisons. Verify: run the conhost targets `terminal_keybindings`, `terminal_composer`, `terminal_turn_keys`, `terminal_questions`, `terminal_selection`, `terminal_scrolling`, `terminal_screen_reader`, `terminal_tool_rows`, `terminal_walkthrough` and report the results.
- [ ] AC7 Update R40 in the ledger with the tests, any finding the recording disproved and the gaps still open. Keep other tickets’ gaps. Verify: regenerate the index and run `make docs-check`.

## Test seam

Extend the screen-reader replay with compact per-step observations. Check Collect input and group rendering in adapter tests. Retain the quiet and announcement timing controls.

Use the stock `tools/conpty-capture` harness for AS2 on conhost at 120x40 (ADRs 0001 and 0083). Save compact observations, build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. For unreachable cases, build from source and name the file, symbol and reason in `coverage`. If a recording disproves a finding, follow the recording, pin it with a test and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: screen/reader-questions-and-groups.
Touches shared: `Conversation::numbered_panel`, `Shell::dispatch` at the reader digit buffer, `draw_with`, `Dialog::key`, `reader::panel_lines` and `entry_lines`.
Out of scope: Changing the decorated transcript, tool execution, permissions or announcement delays.

## Hints (may be stale)

`conversation.rs` omits Collect from `numbered_panel`. `question.rs` turns a digit into Enter. In `reader.rs` the first row before a numbered question gets the prefix regardless of panel type. `Entry::Group` expands only when all members succeeded and have detail.

## Open questions

None.
