---
id: f02-terminal-interaction/69
type: story
title: "Ctrl+Y puts deleted text back in the draft"
status: ready-for-agent
blocked_by: [06, 07]
covers: [R41]
areas: [composer/deleted-text]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 69: Ctrl+Y puts deleted text back in the draft

## Outcome

Demo path: Type a line, press Ctrl+U and follow the hint with Ctrl+Y. The deleted text returns at the cursor.

## Why

Ticket 07 shows the hint but saves no text for Ctrl+Y. Spec: f02-terminal-interaction R41.

## Interfaces

Consumes (exists at this ticket's base):
- `Composer edits the draft and cursor before the next key in a queued write.` (from 06)
- The stash and restore hint comparison (from 07) and the existing Chat action table.

Produces:
- The composer key handler with paste-back on Ctrl+Y and separate stop chord dispatch. Ticket 71 extends the same handler.

## Acceptance criteria

- [ ] AC1 Record `composer-kill-yank-120x40.json`. In a two-line draft press Ctrl+K mid-line and at the end, Ctrl+W after words with punctuation and spaces, and Ctrl+U mid-line. Follow each deletion with Ctrl+Y. Include consecutive forward and backward deletions, a mixed pair, motion or typing between kills, repeated Ctrl+Y, an empty deletion and Ctrl+Y before any kill. Keep each draft, cursor and hint, then submit to a mock Provider. Verify: inspect the steps and final prompt for each case.
- [ ] AC2 Match the deleted ranges and the insertion point. In `chunk-vd2jpngb.js` the Ctrl map `Dr` sends K to `zt` (line end), W to `Mr` (`deleteWORDBefore`) and U to `Sn` (line start). Preserve whole graphemes and paste placeholders (`killRange`). Verify: replay AC1 at AS2 and test the boundaries with a combining mark and a placeholder.
- [ ] AC3 Ctrl+Y inserts the saved text at the cursor (`Wr`). Consecutive forward kills append and backward kills prepend (`it`). An unrelated edit interrupts accumulation (`vn`, `Ln`, `Kr`). Keep the stop chord distinct from Ctrl+K. Verify: compare AC1 rows, cursor and submitted text, then test queued keys and the Chat binding `chat:defaultToNewerModel` with no Model offer.
- [ ] AC4 Match the Ctrl+U hint for short and long deletions. `Sn` tests a length of at least 3 in the ordinary draft and sets 5000 ms. Verify: compare lengths just below and at the threshold with a controlled clock and replay the last two `steps` of `composer-stash-replacement-120x40.json` including row 35.
- [ ] AC5 Add proof for the four keys to R41 and retain any gaps after 06. Verify: regenerate the index and run `make docs-check`.

## Test seam

Replay the draft through `terminal_composer`. Test accumulation and hint expiry with the composer clock. Keep the empty Ctrl+Y case in the undo replay.

Use the stock harness for AS2 on conhost at 120x40 (ADR 0001). Save build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. Build unreachable cases from source and name the reason and symbols in `coverage`. If the recording contradicts this ticket, follow it and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: composer/deleted-text.
Touches shared: the draft and the composer key handler after 06 and 07.
Out of scope: Cmd+K, Ctrl+L and Esc (06), Vim registers and Meta+Y cycling.

## Open questions

None.
