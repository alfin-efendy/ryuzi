---
id: f02-terminal-interaction/78
type: story
title: "Give Vim first use of Esc and distinguish Ctrl+Y from a put"
status: ready-for-agent
blocked_by: []
covers: [R50, R41]
areas: [composer/vim-turn-keys]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 78: Give Vim first use of Esc and distinguish Ctrl+Y from a put

## Outcome

Demo path: Queue a prompt during a Turn in Vim INSERT. Press Esc, inspect the mode and queue, then press Esc in NORMAL. Compare Ctrl+Y and `p` after deleting and yanking different words.

## Why

Esc can reach the Turn before Vim. The current paste tests cannot distinguish the kill buffer from a Vim register. Spec: f02-terminal-interaction R50, R41.

## Interfaces

Consumes (exists at this ticket's base):
- The Vim modes and registers, the composer’s kill buffer and the held Turn of `queued-prompt-120x40.json` (`expected.esc`).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `vim-turn-keys-120x40.json` first. Set `editorMode` to `vim` in fullscreen. Hold a Turn at the mock Provider with and without a queued prompt. Press Esc separately in INSERT, NORMAL, VISUAL (`v`) and VISUAL LINE (`V`). Repeat with Ctrl+Y after the distinct edits in AC3 and compare with idle trials. Verify: capture the indicator, selection, draft, cursor, queue, interruption and request order before and after each key and after release.
- [ ] AC2 Route Esc by the mode in AC1 before either Turn cancellation path. In `chunk-7efwbsvy.js`, `setVimEditing` excludes NORMAL. `NCe` includes that flag in `isEscapeTaken` and `KH` tests `pass` before `stop-turn` in `pvo`. Verify: replay AC1 and test that one press has only the recorded effect. Check a NORMAL interruption with queued replacement against `expected.esc` and test Esc during a pending visual command (`chunk-d3cxpte3.js` `an`).
- [ ] AC3 Kill one word with Ctrl+W in INSERT. Yank a different word with `yiw` in NORMAL. In fresh copies try Ctrl+Y in each mode and `p` and `P` in NORMAL. Repeat after a line yank with `yy`. Verify: compare inserted text and cursor with AC1. Check that INSERT and NORMAL use `chunk-vd2jpngb.js` `Dr` and `Wr` and that `chunk-d3cxpte3.js` `Ee` puts from the register.
- [ ] AC4 Match the mode after Ctrl+Y in both visual selections. The Ctrl branch of `chunk-d3cxpte3.js` `an` leaves the selection and consumes the key without pasting. Verify: check unchanged text, mode and cursor, then use the two paste paths again to expose any change to either buffer.
- [ ] AC5 Run the shared terminal cases alongside the new comparisons. Verify: run the conhost targets `terminal_waiting`, `terminal_keybindings`, `terminal_composer`, `terminal_turn_keys`, `terminal_questions`, `terminal_selection`, `terminal_scrolling` and report the results.
- [ ] AC6 Update R50 and R41 in the ledger with the tests, any finding the recording disproved and the gaps still open. Keep other tickets’ gaps. Verify: regenerate the index and run `make docs-check`.

## Test seam

Compare `terminal_composer` and `terminal_waiting` with the mock request log. Exercise both cancellation paths with a scripted Turn and assert the mode immediately after dispatch.

Use the stock `tools/conpty-capture` harness for AS2 on conhost at 120x40 (ADRs 0001 and 0083). Save compact observations, build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. For unreachable cases, build from source and name the file, symbol and reason in `coverage`. If a recording disproves a finding, follow the recording, pin it with a test and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: composer/vim-turn-keys.
Touches shared: `Shell::dispatch` at Esc, `Conversation::key`, `Composer::vim_key` and `visual_key`.
Out of scope: New Vim commands, Model offers and changes to the stop chord.

## Hints (may be stale)

In `conversation/key_handling.rs` and `shell.rs`, check the running Turn and `send_waiting` before `Composer::handle`. The visual Ctrl list in `composer/vim.rs` omits Ctrl+Y. The fallback consumes it. Compare `composer/keys_history.rs` and `vim-registers-and-repeat-120x40.json` (`expected.cases`).

## Open questions

None.
