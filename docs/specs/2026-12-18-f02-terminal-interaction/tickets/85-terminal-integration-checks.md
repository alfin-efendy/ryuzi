---
id: f02-terminal-interaction/85
type: task
title: "Share the detailed clock and check terminal integration after the merges"
status: ready-for-agent
blocked_by: []
covers: [R23, R57, R22]
areas: [terminal/integration-checks]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 85: Share the detailed clock and check terminal integration after the merges

## Outcome

The detailed transcript uses the configured clock for Agent and reply stamps. The terminal tests pin the existing Ctrl+C order and preserve the frame and variable rules through cleanup.

## Why

The Agent path still reads a separate clock. The merged selection and dialog paths lack a test together. D22 covers both clocks. Spec: f02-terminal-interaction R23, R57, R22.

## Interfaces

Consumes (exists at this ticket's base):
- `Preferences::at`, the reply clock, synthetic clipboard, scripted Turn and dialog helpers, frame tests and the existing highlighter and glyph comparisons.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Use the reply’s configured time conversion and format for the Agent stamp in `tool_event`. Verify: first show the mismatch with a fixed instant. Compare Agent and reply in Europe/Dublin in winter and summer, the UTC override and an unknown zone using ticket 73’s clock tests. Retain the Model and alignment. Replay `message-timestamps-120x40.json` `variants` in `terminal_shell`.
- [ ] AC2 Pin the existing Ctrl+C dispatch order. With `copyOnSelect` false select reply text while a Turn runs and separately with a question dialog open. Verify: assert one clipboard write, cleared selection, no interruption, answer, dismissal or armed exit. Test a subsequent press without a selection against the existing dialog and Turn paths. Repeat with automatic copy and check `interrupt_selection` avoids a second write.
- [ ] AC3 Remove the broad `allow(dead_code)` attributes on `grammars`, `registry`, `runtime` and `Glyphs`. Remove unused code or gate test-only paths with `cfg(test)`. Verify: check non-test compilation without new allowances, including `registry::highlight`, `runtime::tokenize`, `SHELL` and unused glyph fields. Keep production `bounded`, `line_cost` and both glyph choices. Run the registry, runtime and glyph tests.
- [ ] AC4 Give `Frame::above` and `above_with` a named result with rows, prompts, entry ends, roles and marks. Replace positional callers and remove both `clippy::type_complexity` allowances. Verify: compare frame tests before and after for wrapped entries, hidden characters, selection, colours and marks. Run formatting and Clippy checks.
- [ ] AC5 Share the variable value parsing in `debug::truthy`, `reader::yes_or_no`, `AltGr::from_vars` and the header path in `building.rs`. Verify: before and after, table-test case, whitespace, true and false spellings, empty, missing and unknown values. Preserve the reader’s optional result, `WT_SESSION` fallback and the header’s special trimming of U+FEFF and U+0085.
- [ ] AC6 Remove the three discarded variable reads in `start_renderer` and use `RYUZI_AX_PREPARK_MS` in the `end_announcements` comment (ADR 0004). Verify: inspect the diff and replay `renderer-variables-120x40.json` cases e and the screen-reader announcement tests.
- [ ] AC7 Run the shared terminal cases alongside the new comparisons. Verify: run the conhost targets `terminal_shell`, `terminal_renderer`, `terminal_theme`, `terminal_keybindings`, `terminal_composer`, `terminal_turn_keys`, `terminal_questions`, `terminal_selection`, `terminal_scrolling`, `terminal_screen_reader`, `terminal_tool_rows`, `terminal_walkthrough` and report the results.
- [ ] AC8 Correct the two proof references in the ledger. Give `bash-process-control-120x40.json` in R79 its `tests/fixtures/authorization/` folder and the R4 case (f) test its full `apps/cli/src/adapters/input/tui/tests/highlighting.rs::replies_take_the_colours_case_f_records` name. Verify: resolve both references, add the clock and selection tests to the relevant rows, regenerate the index and run `make docs-check`.

## Test seam

Run adapter tests before and after. Use existing fixtures and the AS2 conhost lane (ADRs 0001 and 0083). No new recording. The selection guard follows `chunk-7efwbsvy.js` `IB` and `chunk-b91r404j.js` `$t` predispatch. `chunk-xxmeht65.js` `f0o` preserves a selection on Esc.

## Scope

Owns: terminal/integration-checks.
Touches shared: `conversation/running.rs` at `tool_event` and `end_block`, tests around `Shell::bind`, `view.rs`, `highlight.rs` and its modules, `glyphs.rs`, the variable readers, `boot.rs` and the ledger.
Out of scope: Reordering Ctrl+C, changing any setting, new clock formats, replacing the harness or rewriting completed tickets.

## Hints (may be stale)

In `apps/cli/src/adapters/input/tui/` the Agent path calls `process::clock()`. The reply uses `preferences.clock(true)`. `boot.rs` discards `RYUZI_NEW_RENDERER`, `RYUZI_DISABLE_VIRTUAL_SCROLL` and `RYUZI_ALT_SCREEN_FULL_REPAINT`. Compare `apps/cli/src/adapters/input/tui/tests/shortcuts.rs` and `terminal_selection` for the selection controls.

## Open questions

None.
