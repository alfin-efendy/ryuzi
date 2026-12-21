---
id: f02-terminal-interaction/84
type: story
title: "Review cleaned prompts before queuing and respect shell mode"
status: ready-for-agent
blocked_by: []
covers: [R78, R53, R54]
areas: [composer/cleaning-by-mode]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 84: Review cleaned prompts before queuing and respect shell mode

## Outcome

Demo path: During a Turn paste a prompt containing a bidi override. Inspect the cleaned draft, edit it and press Enter again. Switch to shell mode and compare review and spelling marks.

## Why

The composer assumes every draft is a prompt. The spelling checker follows shell commands and the hidden-character replay skips a grouped label. Spec: f02-terminal-interaction R78, R53, R54.

## Interfaces

Consumes (exists at this ticket's base):
- The prompt cleaner, queue, shell mode, test checker, grouped Read row and AskUserQuestion Other input already in the terminal adapter.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `prompt-review-120x40.json` first in fullscreen. Hold a Turn at the mock Provider. Paste clean text, text with an internal U+200B, U+200B alone and text with U+202E in separate trials. Press Enter, then edit and confirm a held draft or leave it unconfirmed through release. Repeat the bidi paste and Enter in Other. Include the shell and spelling controls below. Verify: capture cursor, notice, queue and history, echoed text, checker log, tool answer and ordered requests before and after confirmation and release.
- [ ] AC2 Apply review before a prompt enters the queue. In `chunk-7efwbsvy.js` the `prompt-invisible-removed` branch returns on review. `chunk-19h2agpx.js` `DFn` includes bidi removals. Verify: compare AC1 for ordinary removal, empty result and held text. Assert that only confirmation queues the reviewed prompt, once, with the final edits. Compare the next request after release.
- [ ] AC3 Keep question Enter on the answer path. Verify: compare Other with AC1 and `Dialog::key` in `question.rs`. Check the answer text reaching the mock Provider, no composer cleaning notice and no extra queued prompt.
- [ ] AC4 Use the actual mode for `DFn`’s non-prompt guard. Replay `prompt-cleaning-120x40.json` `cases.shell`. Verify: compare `shell-enter` with the held `echo hi` draft and `shell-confirm` with execution. Check that the first Enter records no command in history and causes no execution.
- [ ] AC5 With the test checker of `draft-spelling-120x40.json` `cases.auto-all`, type the same misspelling in a prompt, after entering shell mode with `!`, and back in a prompt. `chunk-7efwbsvy.js` passes `active` to `$Ie` only in prompt mode. Verify: compare marks and checker input with AC1. Test that an outstanding answer cannot mark shell text and checking resumes in prompt mode.
- [ ] AC6 Compare the full grouped label in `hidden_characters_follow_the_variable_as_recorded`. `hidden-characters-120x40.json` `cases` for unset, 1 and 0 all show `Read 1 file` in `reply.rows` at row 12. Verify: compare that row including its indentation at the test’s existing `moved(12)` position. Retain the marker and request checks and remove obsolete coverage exclusions.
- [ ] AC7 Run the shared terminal cases alongside the new comparisons. Verify: run the conhost targets `terminal_waiting`, `terminal_shell_mode`, `terminal_spelling`, `terminal_keybindings`, `terminal_composer`, `terminal_turn_keys`, `terminal_questions`, `terminal_selection`, `terminal_scrolling`, `terminal_screen_reader`, `terminal_tool_rows`, `terminal_walkthrough` and report the results.
- [ ] AC8 Update R78, R53 and R54 in the ledger with the tests, any finding the recording disproved and the gaps still open. Keep other tickets’ gaps. Verify: regenerate the index and run `make docs-check`.

## Test seam

Use the existing spelling stand-in and the mock Provider. Keep prompt cleaning (R78) distinct from the display variable (R54, D23). Check queue and history at the shell boundary.

Use the stock `tools/conpty-capture` harness for AS2 on conhost at 120x40 (ADRs 0001 and 0083). Save compact observations, build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. For unreachable cases, build from source and name the file, symbol and reason in `coverage`. If a recording disproves a finding, follow the recording, pin it with a test and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: composer/cleaning-by-mode.
Touches shared: `Composer::enter`, `clean_prompt`, `Shell::read_effects` at `spelling.follow` and `terminal_composer` at the grouped row.
Out of scope: New character classes, cleaning during paste, changing Bash execution or changing the grouping rules.

## Hints (may be stale)

`composer/cleaning.rs` passes `true` to `held_for_review`. `composer/enter_run_menu.rs` checks `self.shell` only after cleaning. `shell.rs` follows every draft. The test in `apps/cli/tests/terminal_composer.rs` accepts any nonempty indented label without a marker.

## Open questions

None.
