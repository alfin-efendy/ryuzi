---
id: f02-terminal-interaction/06
type: story
title: "The composer matches its editing, paste and clearing recordings"
status: ready-for-agent
blocked_by: [03]
covers: [R41, R42, R48]
areas: [composer/editing-and-clearing]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The composer matches its editing, paste and clearing recordings

## Outcome

Four recordings of the reference that no test compares yet are compared, and Ctrl+L and Cmd+K are built as the reference builds them. The recordings are the newlines and the Esc pair, the queued keys and the paste hint in the classic renderer, and the draft kept over Esc. Ctrl+L and Cmd+K force a full redraw of the screen and keep the draft (see Why). Demo path: type a draft of two lines, press Ctrl+L, and see the same rows and the same cursor. Press Esc twice within the reference's gap and see the draft cleared into the history.

## Why

R41 is partial: `tests/fixtures/terminal/composer-newlines-and-escape-120x40.json` and `tests/fixtures/terminal/composer-keys-queued-classic-120x40.json` are compared by no test. R42 is partial: `tests/fixtures/terminal/paste-hint-clear-classic-120x40.json` is compared by no test. R48 is partial: Ctrl+L and Cmd+K are not built, and `tests/fixtures/terminal/draft-escape-120x40.json` is compared by no test.

The reference binds both keys to one handler. The actions are `chat:clearInput` on `ctrl+l` and `chat:clearScreen` on `cmd+k` (chunk-z0vtgbmd.js), and both run the same function in chunk-7efwbsvy.js, which increments a counter whose effect calls `forceRedraw` on the output stream. Neither touches the draft. The R48 row of the spec says that Ctrl+L clears the draft. That does not match the source, and the recording of AC1 decides it. Spec: f02-terminal-interaction R41, R42, R48.

## Interfaces

Consumes (exists at this ticket's base):
- The action table with `chat:clearInput` on `ctrl+l` and `chat:clearScreen` on `cmd+k`, and the way to attach an effect to an action (from 03). The decoded `super` modifier that Cmd+K needs comes with it (from 02, through 03).
- The composer's editing, its paste placeholder and its Esc pair (existing; the tests `composer_editing_in_the_fullscreen_renderer`, `composer_editing_in_the_classic_renderer`, `queued_composer_keys`, `a_second_paste_expands_the_last_placeholder` and `esc_twice_clears_the_draft_into_the_history` pass).

Produces (69 builds on this editing path):
- `Composer edits the draft and cursor before the next key in a queued write.` Keep this path for 69.
- The effect of `chat:clearInput` and `chat:clearScreen`: the whole screen is written again, and the draft, the cursor and the Session are unchanged.

## Acceptance criteria

- [ ] AC1 The reference's Ctrl+L and Cmd+K are recorded as a new fixture under `tests/fixtures/terminal/`, by the measuring rules of `AGENTS.md`, at 120x40: with a two-line draft, Ctrl+L (the harness's `keys` step) and then Cmd+K (the harness's `raw` step, `CSI 107 ; 9 u`), each followed by a snapshot, and with an empty draft the same two keys. Verify: manual: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R48: Given a draft, when Ctrl+L or Cmd+K is pressed, then the rows, the draft and the drawn cursor are those of the AC1 recording, and no request is sent. Verify: AS2 test against the AC1 fixture at 120x40.
- [ ] AC3 R48: Given the Turn is running and a draft is typed, when Esc is pressed, then the Turn is interrupted and the unsent draft is kept, as `tests/fixtures/terminal/draft-escape-120x40.json` records (its `draft-escape-held` variant). Given an Esc pair, then the draft is cleared into the history when the gap between the two presses is the short one of `tests/fixtures/terminal/composer-newlines-and-escape-120x40.json` (run 2, 593 ms) and is kept when it is the long one (run 1, 995 ms), and the cleared four-line draft is the history entry that fixture records. Verify: AS2 test against both fixtures at 120x40; the existing test `esc_twice_clears_the_draft_into_the_history` keeps passing.
- [ ] AC4 R41: Given a draft, then Shift+Enter submits it in a terminal that does not report Shift as a distinct key, Ctrl+J, a backslash with Enter and Alt+Enter each open a new row, and the rows, the editor hint and the drawn cursor after each key are those of `composer-newlines-and-escape-120x40.json`. Given the classic renderer, then the keys Home, Right, Backspace, Delete and Meta+F move and delete as the `keysEdit` entry of `tests/fixtures/terminal/composer-keys-queued-classic-120x40.json` records. Verify: AS2 test against both fixtures at 120x40.
- [ ] AC5 R42: Given the classic renderer and a paste of five lines, then the draft is `[Pasted text #1 +4 lines]` with the hint `paste again to expand` on row 8, Ctrl+C and the Esc pair clear it, and the footer after the hint is the one `hintEndings` of `tests/fixtures/terminal/paste-hint-clear-classic-120x40.json` records for each of its four endings. Verify: AS2 test against that fixture at 120x40.
- [ ] AC6 Cite the new tests in `ledger.md` and mark R42 and R48 `delivered` when the comparisons close their gaps. Keep R41 `partial` with the missing Ctrl+K, Ctrl+W, Ctrl+U and Ctrl+Y cases assigned to 69. Regenerate `index.md`. Verify: inspect the rows, run `make docs-check` and check that `make docs-index` leaves no change.

## Test seam

Use the stock harness on build 2.1.337. Follow the recording over this ticket and report differences. Build unreachable cases from source and name the symbols and reasons in `coverage`. Stop for a decision only if recording and source disagree, two behaviours remain possible or an ADR must change.

Guards, true before the work and kept: the tests named in Interfaces.

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The harness records at 120x40, so every comparison is at 120x40. Tests are in `apps/cli/tests/terminal_composer.rs` and `apps/cli/tests/terminal_default_renderer.rs`.

## Edge cases to pin

- The Esc gap decides between keeping and clearing the draft. The two recordings give the two sides, and the exact threshold is not recorded (the fixture's coverage says so). Do not pin a value between 593 and 995 ms.
- Ctrl+L with an empty draft changes nothing on screen.

## Scope

Owns: composer/editing-and-clearing.
Touches shared: the composer key handler and queued edits, before 69.
Out of scope: Ctrl+K, Ctrl+W, Ctrl+U and Ctrl+Y (69). Cmd+K stays here. The history search, stash and undo (07). Scrolling, which is not built by redraw (the Scroll context of 04 and ticket 26).

## Hints (may be stale)

The new effect goes with the table's other effects. The reference's handler is the function bound to `chat:clearInput` and `chat:clearScreen` near `forceRedraw` in chunk-7efwbsvy.js.

## Open questions

None.
