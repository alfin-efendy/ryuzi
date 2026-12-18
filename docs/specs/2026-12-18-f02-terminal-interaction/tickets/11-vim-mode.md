---
id: f02-terminal-interaction/11
type: story
title: "The draft is edited in Vim modes"
status: draft
blocked_by: [03]
covers: [R50]
areas: [composer/vim-mode]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: The draft is edited in Vim modes

## Outcome

With the setting `editorMode` set to `vim`, the draft is edited in the reference's NORMAL, INSERT, VISUAL and VISUAL LINE modes, with its motions, operators, text objects, counts, find commands, registers and undo, and a mode indicator under the draft. The setting `vimInsertModeRemaps` maps a two-character sequence typed in INSERT mode to `<Esc>`. With `editorMode` `normal` or unset, nothing changes. Demo path: set `editorMode` to `vim`, type `hello world`, press Esc, then `0`, `dw` and `p`, and compare the draft, the cursor and the indicator with the recording.

## Why

R50 is unmeasured: nothing records Vim mode, and Ryuzi has none. `settings.rs` knows the key `editorMode` by name only. Spec: f02-terminal-interaction R50.

The reference's Vim code is chunk-d3cxpte3.js. Its command state machine has the states `idle`, `count`, `operator`, `operatorCount`, `operatorFind`, `operatorTextObj`, `find`, `g`, `operatorG`, `replace` and `indent`. Its commands include `h l j k gj gk w b e W B E 0 ^ $ G gg %`, `f F t T ; ,`, the operators `d c y > <`, `r ~ x X s S J p P D C Y u`, `i I a A o O`, and `v V`. Its text objects are `w W`, the bracket pairs `( ) b`, `[ ]`, `{ } B`, `< >` and the quotes `"`, `'` and `` ` ``. The value of `editorMode` is `normal` or `vim` (chunk-w5hzhzjk.js).

## Interfaces

Consumes (exists at this ticket's base):
- The action table and its lookup, so that the Esc action and the keys of the draft are routed by context (from 03).
- The composer's draft, its cursor, its undo and its Esc pair (existing; ticket 07 adds undo with Ctrl+_).
Produces (exact, because ticket 30 builds on the mode indicator):
- The setting `editorMode` read as `normal` or `vim` (any other value is ignored) and the setting `vimInsertModeRemaps`, an object whose keys are two characters and whose only accepted value is `<Esc>` in any case. A key is kept when, after NFC normalisation, it is exactly two characters, none a control or separator, and two cells wide in all (chunk-d3cxpte3.js `hn`). Other entries are dropped.
- The mode indicator text `-- INSERT --`, `-- VISUAL --` and `-- VISUAL LINE --` (chunk-7efwbsvy.js: `-- ${mode} --`), with the mode names as that text writes them.

## Acceptance criteria

- [ ] AC1 The reference's Vim editing is recorded as fixtures under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`, at 120x40, with `editorMode` `vim` in the profile's `settings.json` and typed text sent by the harness's `text` and `keys` steps. The recording covers each of these groups with its drafts, rows, drawn cursor and indicator row: the start state and Esc from INSERT; every motion listed in Why, with and without a count; each operator with a motion, doubled, and with each text object; `f F t T` with `;` and `,`; `r ~ x X s S J p P D C Y u`; `i I a A o O`; `v` and `V` with an operator; and Esc in NORMAL with a draft and with an empty draft. It also covers `vimInsertModeRemaps` `{"jj": "<Esc>"}` with `jj` typed fast and apart, and a rejected entry (three characters, and a value other than `<Esc>`). Verify: manual: the fixtures exist, their `comparator` field names build 2.1.337, their `size` is 120x40, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R50: Given `editorMode` `vim`, then each recorded key sequence of AC1 leaves the draft text, the cursor, the register contents that a later `p` shows, and the mode indicator as the recording has them. The draft logic is a pure function of the text, the cursor, the mode and the pending command state, so that every recorded sequence is also a row of a unit test. Verify: unit test of the Vim state machine over every recorded sequence, and AS2 test against the fixtures at 120x40.
- [ ] AC3 R50: Given `editorMode` `normal` or unset, or a value that is neither, then the keys `h`, `0`, `dd`, `u` and Esc type or act as they do without Vim, and no indicator is drawn. Given `vimInsertModeRemaps` with `{"jj": "<Esc>"}`, then `jj` typed in INSERT mode returns to NORMAL mode as the AC1 recording shows, and the rejected entries have no effect. Verify: AS2 test against the AC1 fixtures at 120x40, and a unit test of the remap filter.
- [ ] AC4 R50: Given Vim mode, then Esc in INSERT mode leaves the draft intact and enters NORMAL mode, and Esc in NORMAL mode does not start the Esc pair that clears a draft, as the AC1 recording shows. Verify: AS2 test against the AC1 fixtures at 120x40.
- [ ] AC5 The ledger row of R50 in `ledger.md` has the state `delivered`, names the new tests as proof and has no gap, and `index.md` is regenerated. Verify: read the row; `make docs-check` prints no failure; `make docs-index` leaves no change.

## Test seam

The Vim state machine is a unit seam: a pure function of the draft text, the cursor offset, the mode, the register and the pending command, with no I/O. Screen output is AS2 of the root spec: keys and text observed through terminal cells and the cursor, on conhost under `tools/conpty-capture/` (ADR 0001), at 120x40, the size the harness records. The setting is observed at AS4 through the profile.

## Edge cases to pin

- A cursor offset in NORMAL mode rests on a grapheme start, as the reference does after a motion (chunk-7efwbsvy.js `_v` with NFC text).
- A tab counts as the cell width to the next stop (chunk-d3cxpte3.js `Ge`).

## Scope

Owns: composer/vim-mode.
Touches shared: the composer's key handler and the draft's cursor rule.
Out of scope: The `/config` row that sets `editorMode` (another family). The Esc pair and the clearing of the draft (06).

## Hints (may be stale)

The reference module is chunk-d3cxpte3.js, and its key handler for the draft is in chunk-7efwbsvy.js. The reference lists no `/vim` command in this build (research/surface.md).

## Open questions

Larger than M: split before it is built.
