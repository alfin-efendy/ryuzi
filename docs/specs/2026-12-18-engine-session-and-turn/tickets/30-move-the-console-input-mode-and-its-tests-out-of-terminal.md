---
id: engine-session-and-turn/30
type: task
title: "Move the console input mode and its tests out of terminal.rs"
status: ready-for-agent
blocked_by: [29]
covers: [R8, SC1, SC4, R21, SC2, R22]
areas: [shell/terminal]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: Move the console input mode and its tests out of terminal.rs

## Outcome

This ticket moves one seam out of `apps/cli/src/adapters/input/tui/terminal.rs`, into a module file of its own beside it: the console input mode, in its Windows and other-platform versions, with the Windows mode's test module (about 2,060 lines) in a test module file of its own beside the mode, its test names unchanged. The program behaves as before, and every test keeps its name and its assertions. This ticket ends the split of `terminal.rs` (R8): afterwards the file holds no item of the seams the spec's table "Split seams" lists for it, and its landing follows the gate queue.

## Why

Step 2 of the refactor: smaller files, so that the Session assembly and the Turn driver can move without a review of thousands of lines at once. Only the shell uses this file, and the compiler and the shell tests catch a wrong move. Spec: engine-session-and-turn R8, SC1, SC4, R21, SC2, R22; Design, "Split seams".

## Interfaces

Consumes (exists at this ticket's base):
- `terminal.rs` with the seams of 29 and the tickets before it in module files of their own (from 29)
Produces (exact, because 32 builds on it):
- `terminal.rs` with every seam of R8 in a module file of its own beside it. Every moved item keeps its name. An item used outside its new module takes the narrowest visibility that compiles (`pub(super)`, then `pub(crate)`), and nothing else about it changes. Callers change only their `use` lines and module paths.

## Acceptance criteria

- [ ] AC1 Given `terminal.rs` at this ticket's base, when the change lands, then this seam has a module file of its own beside it: the console input mode, in its Windows and other-platform versions, with the Windows mode's test module (about 2,060 lines) in a test module file of its own beside the mode, its test names unchanged. `terminal.rs` defines none of the moved items. Each moved item keeps its name, and an item that was not `pub` is now at most `pub(crate)`, and only where a caller outside its new module needs it. Verify: `git diff --color-moved` shows the blocks as moved, the review of the diff finds no visibility wider than that, and a search of `terminal.rs` for the moved item names finds only `use` lines and module declarations.
- [ ] AC2 Given the inline tests that exercise the moved code, when the test list is printed before and after the change, then both lists hold the same test function names, and the moved tests appear under their new module path. Verify: `./tools/test/test.ps1 -p ryuzi --bins -- --list` before and after, compared.
- [ ] AC3 Given a ledger row or another document that cites a test this ticket moves as `<file>::<function>`, then it cites the new file, and `make docs-check` passes. Every approved spec or ticket set whose path or proof text this change edits is approved again in the same change, a spec with `spec.mjs approve` and a ticket set with `tickets.mjs approve` (R21, D45). Verify: `make docs-check`, a search of `docs/` for the old proof of each moved test finds none, and the `check` of each spec and ticket set the change edits reports no change after approval.
- [ ] AC4 Given the spec's table "Split seams", then `terminal.rs` holds no item of any seam it lists for R8. It keeps only what no seam names, its module declarations and its `use` lines. Verify: a review of the remaining file against the table.

## Test seam

The existing tests guard this ticket: their names and assertions stay as they are (SC1), and only `use` lines and module paths change. The ticket test command of the epic's Binding constraints passes after the merge. No new test is needed.

This ticket ends the chain of R8, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds the whole split before main fast-forwards to it (SC2, R22).

## Scope

Owns: shell/terminal.
Touches shared: the ledger rows of the moved tests, and the documents Hints lists.
Out of scope: any change of behaviour or of a name; any item made `pub` beyond the crate; the other seams of the file (29); the test-only files the spec leaves whole.

## Hints (may be stale)

- The approximate line ranges of the seams are in `docs/specs/2026-12-18-engine-session-and-turn/research/files.md`. Where two ranges overlap, the spec's table "Split seams" names one seam.
- The Windows and the other platforms' versions stay behind their `#[cfg]` attributes in the new files.
- Ledger rows cite tests of this file: f02 rows for `turn_keys_renderer_switch` and `native_wheel_counts_notches_and_ignores_movement`.
- Documents that name the file (R21). A cited path stays valid, because the file stays; a sentence that says the file holds an item this ticket moves does not, and names the new module in the same change: `docs/specs/2026-12-18-f02-terminal-interaction/ledger.md`.
- Module names are the builder's choice (spec, "Left to the builder"). Which inline tests move with each seam is the builder's choice too, as long as the names stay.

## Open questions

None.
