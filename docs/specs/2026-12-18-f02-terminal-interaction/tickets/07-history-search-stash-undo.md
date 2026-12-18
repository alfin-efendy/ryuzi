---
id: f02-terminal-interaction/07
type: story
title: "The composer searches the history, stashes the draft and undoes edits"
status: ready-for-agent
blocked_by: [03]
covers: [R45, R46, R47]
areas: [composer/history-stash-undo]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: The composer searches the history, stashes the draft and undoes edits

## Outcome

Ctrl+R opens a search panel over the prompt history that filters as the user types and puts the selected prompt in the draft on Enter. Ctrl+S stashes the draft and brings it back after the next submit. Ctrl+_ undoes the draft's edits one step at a time. Demo path: send `alpha one` and `beta two`, press Ctrl+R, type `alp` and press Enter, and see `alpha one` in the draft with no new request. Then type `one`, press Ctrl+S, send `go`, and see `one` back in the draft.

## Why

R45 is measured: Ryuzi has no history search. R46 is measured: Ryuzi has no draft stash. R47 is measured: Ryuzi has no undo. Three recordings exist: `composer-history-search-120x40.json`, `composer-stash-replacement-120x40.json` and `composer-undo-steps-120x40.json`. The history recording does not measure Ctrl+S inside the panel, the navigation keys or Esc inside the panel, so those are recorded here. Spec: f02-terminal-interaction R45, R46, R47.

## Interfaces

Consumes (exists at this ticket's base):
- The action table with the Chat actions `history:search`, `chat:stash` and `chat:undo` and the HistorySearch actions, and the way to attach an effect to an action (from 03).
- The prompt history in `history.jsonl` and the Up and Down walk through it (existing).
Produces (exact, because no other ticket builds on it):
- The effects of `history:search`, `historySearch:next`, `historySearch:accept`, `historySearch:cancel`, `historySearch:execute`, `historySearch:cycleScope`, `chat:stash` and `chat:undo`.

## Acceptance criteria

- [ ] AC1 The reference's panel keys that the history recording does not measure are recorded as a new fixture under `tests/fixtures/terminal/`, by the measuring rules of `AGENTS.md`, at 120x40: with three prompts in the history, Ctrl+R then Ctrl+R again, Down and Up, Ctrl+S, Tab, Esc and Ctrl+C, each in its own launch or after a new Ctrl+R, with a snapshot after each. Verify: manual: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R45: Given the Session sent `alpha one` and `beta two`, when Ctrl+R is pressed, then the panel shows `  Search prompts · everywhere`, the newer prompt selected and previewed, and the hint `  ↑/↓ to navigate · ctrl+s to change scope · Enter to use · Esc to cancel`; when `alp` is typed, then only `alpha one` remains; when Enter is pressed, then the panel closes, the draft is `alpha one` with the cursor at its end, and no request is sent; when Esc is pressed, then the draft remains. Every row and the cursor are those of `tests/fixtures/terminal/composer-history-search-120x40.json`. The age on each row is a count of seconds and is not compared. The spec's example says that Enter runs the prompt; the recording shows that it does not, and the recording decides. Verify: AS2 test against that fixture at 120x40.
- [ ] AC3 R45: Given the AC1 fixture, then Ctrl+R, Down, Up, Ctrl+S, Tab, Esc and Ctrl+C in the panel do what the fixture records. Verify: AS2 test against it at 120x40.
- [ ] AC4 R46: Given the draft `one`, when Ctrl+S is pressed, then the draft is empty and row 35 shows `draft stashed` after the effort notice. Given then the draft `two` and Ctrl+S, then the first stash is replaced. Given then `go` and Enter, then one request is sent with `go`, the draft after the reply is `two`, and row 35 shows `draft restored`. Given then Ctrl+U and Ctrl+S on an empty draft, then the draft stays empty and the first draft does not return. Every row and the cursor are those of `tests/fixtures/terminal/composer-stash-replacement-120x40.json`. Verify: AS2 test against that fixture at 120x40.
- [ ] AC5 R47: Given the draft built by three writes `aaa`, ` bbb` and ` ccc` with a pause longer than the typing burst between them, when Ctrl+_ is pressed three times, then the draft is `aaa bbb`, `aaa` and then empty, one write per key and the last first, and neither Ctrl+Y nor Ctrl+Shift+_ afterwards restores text. The rows and the cursor are those of `tests/fixtures/terminal/composer-undo-steps-120x40.json`. Verify: AS2 test against that fixture at 120x40.
- [ ] AC6 The ledger rows of R45, R46 and R47 in `ledger.md` have the state `delivered`, name the new tests as proof and have no gap, and `index.md` is regenerated. Verify: read the rows; `make docs-check` prints no failure; `make docs-index` leaves no change.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001), at 120x40, the size the harness records. The history file is also observed at AS4, through the profile after exit (`history.jsonl` lists `alpha one` and `beta two` in AC2). Ctrl+_ reaches the app as the single byte 0x1F.

## Edge cases to pin

- The recording gives no minimum pause for an undo step and no general redo key (its coverage says so). Do not pin either.
- Persistence of the stash across Sessions is not recorded.

## Scope

Owns: composer/history-stash-undo.
Touches shared: none.
Out of scope: Up and Down through the history (delivered), the queued messages (12), and the deletion yank on Ctrl+Y (delivered).

## Hints (may be stale)

The recordings are `tests/fixtures/terminal/composer-history-search-120x40.json`, `composer-stash-replacement-120x40.json` and `composer-undo-steps-120x40.json`. The reference's actions are in chunk-z0vtgbmd.js (`history:search`, `chat:stash`, `chat:undo`, the HistorySearch block).

## Open questions

None.
