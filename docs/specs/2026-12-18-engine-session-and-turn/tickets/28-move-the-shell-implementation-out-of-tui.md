---
id: engine-session-and-turn/28
type: task
title: "Move the Shell implementation out of tui.rs"
status: ready-for-agent
blocked_by: [27]
covers: [R7, SC1, SC4, R21, SC2, R22]
areas: [shell/launch]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Move the Shell implementation out of tui.rs

## Outcome

This ticket moves one seam out of `apps/cli/src/adapters/input/tui.rs`, into a module file of its own beside it: the Shell implementation. The program behaves as before, and every test keeps its name and its assertions. This ticket ends the split of `tui.rs` (R7): afterwards the file holds no item of the seams the spec's table "Split seams" lists for it, and its landing follows the gate queue.

## Why

Step 2 of the refactor: smaller files, so that the Session assembly and the Turn driver can move without a review of thousands of lines at once. Only the shell uses this file, and the compiler and the shell tests catch a wrong move. Spec: engine-session-and-turn R7, SC1, SC4, R21, SC2, R22; Design, "Split seams".

## Interfaces

Consumes (exists at this ticket's base):
- `tui.rs` with the seams of 27 and the tickets before it in module files of their own (from 27)
Produces (exact, because 32 builds on it):
- `tui.rs` with every seam of R7 in a module file of its own beside it. Every moved item keeps its name. An item used outside its new module takes the narrowest visibility that compiles (`pub(super)`, then `pub(crate)`), and nothing else about it changes. Callers change only their `use` lines and module paths.

## Acceptance criteria

- [ ] AC1 Given `tui.rs` at this ticket's base, when the change lands, then this seam has a module file of its own beside it: the Shell implementation. `tui.rs` defines none of the moved items. Each moved item keeps its name, and an item that was not `pub` is now at most `pub(crate)`, and only where a caller outside its new module needs it. Verify: `git diff --color-moved` shows the blocks as moved, the review of the diff finds no visibility wider than that, and a search of `tui.rs` for the moved item names finds only `use` lines and module declarations.
- [ ] AC2 Given `apps/cli/src/adapters/input/tui/tests.rs`, the child test module of `tui.rs`, then it reaches each moved item through its `use` lines only, and no test body changes. Verify: the diff of the test module shows only `use` lines.
- [ ] AC3 Given the spec's table "Split seams", then `tui.rs` holds no item of any seam it lists for R7. It keeps only what no seam names, its module declarations and its `use` lines. Verify: a review of the remaining file against the table.

## Test seam

The existing tests guard this ticket: their names and assertions stay as they are (SC1), and only `use` lines and module paths change. The ticket test command of the epic's Binding constraints passes after the merge. No new test is needed.

This ticket ends the chain of R7, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds the whole split before main fast-forwards to it (SC2, R22).

## Scope

Owns: shell/launch.
Touches shared: documents that cite the file, as Hints lists them.
Out of scope: any change of behaviour or of a name; any item made `pub` beyond the crate; the other seams of the file (26, 27); the test-only files the spec leaves whole.

## Hints (may be stale)

- The approximate line ranges of the seams are in `docs/specs/2026-12-18-engine-session-and-turn/research/files.md`. Where two ranges overlap, the spec's table "Split seams" names one seam.
- The file has no inline tests; its tests stay in `apps/cli/src/adapters/input/tui/tests.rs`. The new module files go into the `tui/` folder beside it.
- No ledger row cites a test of this file by its path.
- Documents that name the file (R21). A cited path stays valid, because the file stays; a sentence that says the file holds an item this ticket moves does not, and names the new module in the same change: `docs/adr/0063-open-a-session-and-drive-a-turn-in-one-engine.md`, `docs/specs/2026-12-18-f10-extensions-and-hooks/research/verification.md`.
- Module names are the builder's choice (spec, "Left to the builder"). Which inline tests move with each seam is the builder's choice too, as long as the names stay.

## Open questions

None.
