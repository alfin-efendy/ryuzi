---
id: f02-terminal-interaction/27
type: story
title: "The mouse selects and copies text in the fullscreen renderer"
status: ready-for-agent
blocked_by: [03, 26]
covers: [R22]
areas: [screen/mouse-selection]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: The mouse selects and copies text in the fullscreen renderer

## Outcome

In the fullscreen renderer the mouse selects text, the selection extends with Shift and the arrow keys and is copied, and the mouse variables turn mouse reporting or clicks off. Demo path: Select text with the mouse, extend it with Shift and the arrow keys, copy it with Ctrl+Shift+C, and start with each of `RYUZI_DISABLE_MOUSE` and `RYUZI_DISABLE_MOUSE_CLICKS`.

## Why

R22 is unmeasured: nothing records mouse selection, and Ryuzi has none. The clipboard commands are F13's. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes (exists at this ticket's base):
- The action table, its contexts and the first-match rule (from 03)
- The visible transcript range and its screen-to-text coordinates (from 26).
- Scroll selection actions (from 04).
- The Windows clipboard writer of the export dialog (existing, the copy callback used by `shell.rs` in `export_clipboard`)
Produces (exact, because other tickets build on it):
- One function takes the selected text and calls the existing Windows clipboard writer. The later migration to `copy_text` belongs to f13-host-handoff/02. This ticket can ship first.

## Acceptance criteria

- [ ] AC1 First record an SGR press, drag and release over reply text using the stock `raw` step in `mouse-selection-120x40.json` under `tests/fixtures/terminal/`. If any of the three reports fails to arrive on the ADR 0001 pseudo console, stop before implementation. Return a `needs-decision` report with what was sent and what arrived, including the bytes and observed rows. The Windows Terminal console host via `CONPTY_DLL` in `tools/conpty-capture` is being added to the harness. Try that host next when available. Building it is outside this ticket. Capture input bytes, mouse modes, highlighted cells and clipboard writes with a stand-in. Repeat with `copyOnSelect` absent, true and false in global state. Include double and triple clicks. Extend with Shift and each arrow, Home and End. Copy with Ctrl+Shift+C and Cmd+C. Try clearing with another click, typing and Esc. Repeat with `CLAUDE_CODE_DISABLE_MOUSE` and `CLAUDE_CODE_DISABLE_MOUSE_CLICKS` set to 1 separately and a false first variable with the second true. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id of the run.
- [ ] AC2 R22: Given the AC1 fixture, then Ryuzi highlights the selection in the cells the fixture records, extends it with the six shift keys, shows the copy hint and the copy notice the fixture records, copies the selected text, and clears the selection as the fixture records. Use the Scroll context’s `selection:*` actions. On release copy automatically with `copyOnSelect` true or absent (chunk-7efwbsvy.js `Kyt`). With false wait for explicit copy. Route both through the same function. Verify: a test at the AS2 seam compares the AC1 fixture at 120x40, and a synthetic clipboard compares the write count and exact text at release and after explicit copy.
- [ ] AC3 Match the recorded mouse modes including precedence when both variables are defined. Use `RYUZI_DISABLE_MOUSE` and `RYUZI_DISABLE_MOUSE_CLICKS`. Verify: AS2 compares mode sequences, selection and wheel delivery in all launches.
- [ ] AC4 The ledger row of R22 in `ledger.md` has the state `delivered` with the new test as proof and no gap, `make docs-index` was run and `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Edge cases to pin

- The recording wins. Cite source-only branches in `coverage`. The reference has three mouse modes: `full`, `scroll` (the wheel only) and `off`. A defined `CLAUDE_CODE_DISABLE_MOUSE` gives `off` when it is true and `full` otherwise, and is read before `CLAUDE_CODE_DISABLE_MOUSE_CLICKS`, which gives `scroll` when it is true (chunk-2h7h8xbz.js, `aF`). The recording sets the reference's names; Ryuzi's test sets `RYUZI_DISABLE_MOUSE` and `RYUZI_DISABLE_MOUSE_CLICKS` (ADR 0004).
- The reference's copy keys are `ctrl+shift+c` and `cmd+c`, and its selection keys are `shift+left`, `shift+right`, `shift+up`, `shift+down`, `shift+home` and `shift+end` (chunk-z0vtgbmd.js, Scroll context). The action `selection:clear` has no default key there: what clears a selection is what the AC1 recording shows.

## Scope

Owns: screen/mouse-selection.
Touches shared: the Scroll context's entries of the action table (with 26).
Out of scope: the rows of other tickets of this set, the other copy paths of the clipboard (tmux, OSC 52, the temporary file), which are F13's (f13-host-handoff R3), and 80x24 comparisons that have no recording at that size.

## Hints (may be stale)

- The probe harness: `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` states its rules. The harness launches the reference at 120x40. `tools/conpty-capture/README.md` lists the step actions: there is no mouse step, only `raw` input bytes.

## Open questions

None.
