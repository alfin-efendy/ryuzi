---
id: f02-terminal-interaction/27
type: story
title: "The mouse selects and copies text in the fullscreen renderer"
status: draft               # waits for the answers to the open questions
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
- The Scroll context of the action table, with `pageup`, `pagedown`, `wheelup`, `wheeldown`, `ctrl+home` and `ctrl+end` bound (from 26)
- The Windows clipboard writer of the export dialog (existing, `apps/cli/src/adapters/input/tui/export.rs`)
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's mouse selection is recorded as a new fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures of that folder: a drag over reply text, a double and a triple click, an extension with each of `shift+left`, `shift+right`, `shift+up`, `shift+down`, `shift+home` and `shift+end`, a copy with `ctrl+shift+c`, what clears the selection (a click elsewhere, a typed key and Esc, each tried), and the reference's `CLAUDE_CODE_DISABLE_MOUSE` and `CLAUDE_CODE_DISABLE_MOUSE_CLICKS` set to 1 in two further launches. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id of the run.
- [ ] AC2 R22: Given the AC1 fixture, then Ryuzi highlights the selection in the cells the fixture records, extends it with the six shift keys, shows the copy hint and the copy notice the fixture records, copies the selected text, and clears the selection as the fixture records. The actions are the `selection:*` actions of the Scroll context with the default keys of the reference. Verify: a test at the AS2 seam compares the AC1 fixture at 120x40, and a synthetic clipboard holds the selected text.
- [ ] AC3 Given `RYUZI_DISABLE_MOUSE` set, then mouse reporting is off, and given `RYUZI_DISABLE_MOUSE_CLICKS` set, then only the wheel is reported, as the AC1 fixture's two launches record. Verify: a test at the AS2 seam compares the two launches and the mouse modes the terminal sees.
- [ ] AC4 The ledger row of R22 in `ledger.md` has the state `delivered` with the new test as proof and no gap, `make docs-index` was run and `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Edge cases to pin

- The reference has three mouse modes: `full`, `scroll` (the wheel only) and `off`. A defined `CLAUDE_CODE_DISABLE_MOUSE` gives `off` when it is true and `full` otherwise, and is read before `CLAUDE_CODE_DISABLE_MOUSE_CLICKS`, which gives `scroll` when it is true (chunk-2h7h8xbz.js, `aF`). The recording sets the reference's names; Ryuzi's test sets `RYUZI_DISABLE_MOUSE` and `RYUZI_DISABLE_MOUSE_CLICKS` (ADR 0004).
- The reference's copy keys are `ctrl+shift+c` and `cmd+c`, and its selection keys are `shift+left`, `shift+right`, `shift+up`, `shift+down`, `shift+home` and `shift+end` (chunk-z0vtgbmd.js, Scroll context). The action `selection:clear` has no default key there: what clears a selection is what the AC1 recording shows.

## Scope

Owns: screen/mouse-selection.
Touches shared: the Scroll context's entries of the action table (with 26).
Out of scope: the rows of other tickets of this set, the other copy paths of the clipboard (tmux, OSC 52, the temporary file), which are F13's (f13-host-handoff R3), and 80x24 comparisons that have no recording at that size.

## Hints (may be stale)

- The probe harness: `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` states its rules. The harness launches the reference at 120x40. `tools/conpty-capture/README.md` lists the step actions: there is no mouse step, only `raw` input bytes.

## Open questions

- Can a mouse press, drag and release reach the reference as SGR mouse reports sent by the `raw` step on conhost? The same unproven input as in ticket 26. Waiting for the answer of the orchestrator from a one-case probe, because AC1 needs it.
- Who owns the setting `copyOnSelect`? The family spec of F13 says it belongs to F02 (R22), F13's surface list holds it under R3, and F02's surface list and spec do not mention it. The reference's default is true (chunk-ysk8xgv5.js). Waiting for the answer on the owner row (spec change).
- Which copy path does the selection's copy take: the Windows clipboard writer that exists, or `copy_text` of f13-host-handoff ticket 02, which is to be the one path of every copy? Waiting for the answer on the order of the two tickets.
