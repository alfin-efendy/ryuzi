---
id: f02-terminal-interaction/08
type: story
title: "The draft is edited in the external editor and prefilled at launch"
status: ready-for-agent
blocked_by: []
covers: [R49, R51]
areas: [composer/editor-and-prefill]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: The draft is edited in the external editor and prefilled at launch

## Outcome

The editor hint names an editor whose name is made of grapheme clusters as the reference does. The text of `--prefill` is put in the draft at launch without being submitted, with the notice that the reference pins above the draft. Demo path: launch with `--prefill "hello"` and see `hello` in the draft, the notice and no request; launch with `VISUAL` set to a name with a ZWJ emoji and compare the hint row with the recording.

## Why

R49 is partial: the editor hint for grapheme clusters in `VISUAL` (`tests/fixtures/terminal/editor-hint-graphemes-120x40.json`) is compared by no test. R51 is unmeasured: nothing records `--prefill`, and Ryuzi parses it (`apps/cli/src/adapters/input/cli/hidden.rs`) but does not fill the draft.

The reference reads `--prefill` as the text to put in the draft (chunk-sk23fbq3.js `Vt`). It decodes `--prefill-b64` only when `--deep-link-origin` is also given and `--prefill` is not (chunk-8wnzpmd9.js `qYi`). The deep link is F13's subject (R7 of f13-host-handoff, ticket 07 of that spec). Spec: f02-terminal-interaction R49, R51, decision D13.

## Interfaces

Consumes (exists at this ticket's base):
- The Ctrl+G external editor and the editor name in the hint, with the tests `composer_ctrl_g_edits_the_draft`, `the_editor_name_from_the_ide_table` and `editor_names_are_trimmed_and_every_ide_key_is_named` (existing).
- The parse of the hidden option `--prefill <text>` and of `--prefill-b64 <b64>` (existing, `apps/cli/src/adapters/input/cli/hidden.rs`).
Produces (exact, because no other ticket builds on it):
- The text of `--prefill` as the starting draft of an interactive Session, with the pinned notice. F13's ticket 07 supplies the decoded `--prefill-b64` text to the same place.

## Acceptance criteria

- [ ] AC1 The reference's `--prefill` is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`, at 120x40: with `--prefill` and a short text; with a text of more than 1000 characters; with a two-line text; with `--prefill-b64` alone (a base64url text); and with `--prefill` and no other text typed, then Enter. Each case shows the draft rows, the notice row and the drawn cursor, and the requests that reached the mock. Verify: manual: the fixture exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R51: Given an interactive launch with `--prefill <text>`, then the draft holds the text, the cursor is where the recording puts it, the notice is the recording's (the reference's words are `Pre-filled prompt` and ` · review before pressing Enter`, and for a text longer than 1000 characters `Pre-filled prompt (<n> chars)` and ` · scroll to review it all before pressing Enter`), and no request is sent until Enter. Verify: AS2 test against the AC1 fixture at 120x40.
- [ ] AC3 R51: Given `--prefill-b64` without `--deep-link-origin`, then the draft is empty and no notice is shown, as the AC1 fixture records. Verify: AS2 test against the AC1 fixture at 120x40.
- [ ] AC4 R49: Given `VISUAL` set to each of the four names of `tests/fixtures/terminal/editor-hint-graphemes-120x40.json` (a ZWJ emoji, a skin-tone modifier, a flag and a Han name), then the hint row, the full-width rule above the draft and the drawn cursor are those of the fixture, including the flag case where the cursor is at column 0. The `editorClear` frame after Ctrl+C also matches. Verify: AS2 test against that fixture at 120x40.
- [ ] AC5 The ledger rows of R49 and R51 in `ledger.md` have the state `delivered`, name the new tests as proof and have no gap. For R51 the proof notes that the decoded `--prefill-b64` text is F13's. `index.md` is regenerated. Verify: read the rows; `make docs-check` prints no failure; `make docs-index` leaves no change.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001), at 120x40, the size the harness records. The launch arguments come from the harness's `argv`. The tests are in `apps/cli/tests/terminal_composer.rs` and `apps/cli/tests/terminal_default_renderer.rs`.

## Edge cases to pin

- A prefill text of exactly 1000 characters shows the short notice, and one of 1001 characters shows the long notice with the count (the reference compares the length with 1000, chunk-0vwcd928.js `EGi`). The recording covers a longer text only, so the boundary is a unit test of the notice text.
- `--prefill` in print mode: not interactive, so no draft. Not recorded; the option stays accepted and has no effect there.

## Scope

Owns: composer/editor-and-prefill.
Touches shared: the hidden option parse (`hidden.rs`) keeps its value instead of dropping it.
Out of scope: `--prefill-b64` with `--deep-link-origin`, the repository and fetch notices of a deep link (f13-host-handoff R7). The other hidden options.

## Hints (may be stale)

The reference's notice text is `smt` in chunk-7efwbsvy.js, shown as a pinned warning notification. The recordings are `tests/fixtures/terminal/editor-hint-graphemes-120x40.json` and the hint recordings it names.

## Open questions

None.
