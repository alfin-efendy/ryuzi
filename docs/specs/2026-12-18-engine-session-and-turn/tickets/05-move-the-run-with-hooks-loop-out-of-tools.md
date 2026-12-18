---
id: engine-session-and-turn/05
type: task
title: "Move the run_with_hooks loop out of tools.rs"
status: ready-for-agent
blocked_by: [04]
covers: [R1, SC1, SC4, R21, SC2, R22]
areas: [engine/tools]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: Move the run_with_hooks loop out of tools.rs

## Outcome

This ticket moves one seam out of `crates/ryuzi-engine/src/application/tools.rs`, into a module file of its own beside it: the `run_with_hooks` loop, with the test-only `run_turn`. The program behaves as before, and every test keeps its name and its assertions. This ticket ends the split of `tools.rs` (R1): afterwards the file holds no item of the seams the spec's table "Split seams" lists for it, and its landing follows the gate queue.

## Why

Step 2 of the refactor: smaller files, so that the Session assembly and the Turn driver can move without a review of thousands of lines at once. The tool loop serves both clients, so a wrong move would show in both. Spec: engine-session-and-turn R1, SC1, SC4, R21, SC2, R22; Design, "Split seams".

## Interfaces

Consumes (exists at this ticket's base):
- `tools.rs` with the seams of 04 and the tickets before it in module files of their own (from 04)
Produces (exact, because 32 builds on it):
- `tools.rs` with every seam of R1 in a module file of its own beside it. Every moved item keeps its name. An item used outside its new module takes the narrowest visibility that compiles (`pub(super)`, then `pub(crate)`), and nothing else about it changes. Callers change only their `use` lines and module paths.

## Acceptance criteria

- [ ] AC1 Given `tools.rs` at this ticket's base, when the change lands, then this seam has a module file of its own beside it: the `run_with_hooks` loop, with the test-only `run_turn`. `tools.rs` defines none of the moved items. Each moved item keeps its name, and an item that was not `pub` is now at most `pub(crate)`, and only where a caller outside its new module needs it. Verify: `git diff --color-moved` shows the blocks as moved, the review of the diff finds no visibility wider than that, and a search of `tools.rs` for the moved item names finds only `use` lines and module declarations.
- [ ] AC2 Given the inline tests that exercise the moved code, when the test list is printed before and after the change, then both lists hold the same test function names, and the moved tests appear under their new module path. Verify: `./tools/test/test.ps1 -p ryuzi-engine --lib -- --list` before and after, compared.
- [ ] AC3 Given a ledger row or another document that cites a test this ticket moves as `<file>::<function>`, then it cites the new file, and `make docs-check` passes. Every approved spec or ticket set whose path or proof text this change edits is approved again in the same change, a spec with `spec.mjs approve` and a ticket set with `tickets.mjs approve` (R21, D45). Verify: `make docs-check`, a search of `docs/` for the old proof of each moved test finds none, and the `check` of each spec and ticket set the change edits reports no change after approval.
- [ ] AC4 Given the spec's table "Split seams", then `tools.rs` holds no item of any seam it lists for R1. It keeps only what no seam names, its module declarations and its `use` lines. Verify: a review of the remaining file against the table.
- [ ] AC5 Given `CONTRIBUTING.md`, "Where things live", after the whole split, then each sentence that says where an item of `tools.rs` lives names the module file that holds it now, the tool spec table among them, and `make docs-check` passes. Verify: a review of the section against the split modules, and `make docs-check`.

## Test seam

The existing tests guard this ticket: their names and assertions stay as they are (SC1), and only `use` lines and module paths change. The ticket test command of the epic's Binding constraints passes after the merge. No new test is needed.

This ticket ends the chain of R1, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds the whole split before main fast-forwards to it (SC2, R22).

## Scope

Owns: engine/tools.
Touches shared: the ledger rows of the moved tests, `CONTRIBUTING.md` ("Where things live"), and the documents Hints lists.
Out of scope: any change of behaviour or of a name; any item made `pub` beyond the crate; the other seams of the file (01, 02, 03, 04); the test-only files the spec leaves whole.

## Hints (may be stale)

- The approximate line ranges of the seams are in `docs/specs/2026-12-18-engine-session-and-turn/research/files.md`. Where two ranges overlap, the spec's table "Split seams" names one seam.
- The existing `tools/` submodules (`agent`, `bash`, `mcp`, `monitor`, `plan`, `question`, `read`, `search`, `tasks`, `tool_search`, `web_fetch`, `web_search`) stay as they are.
- Ledger rows cite tests of this file: f07 R48, f08 R39, R40 and R41, f09 R22.
- Documents that name the file (R21). A cited path stays valid, because the file stays; a sentence that says the file holds an item this ticket moves does not, and names the new module in the same change: `CONTRIBUTING.md`, `docs/adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md`, `docs/adr/0048-announce-a-changed-working-directory-with-the-comparators-update.md`, `docs/adr/0063-open-a-session-and-drive-a-turn-in-one-engine.md`, `docs/adr/0072-run-a-background-sub-agent-after-its-launching-turn.md`, `docs/specs/2026-12-18-f07-context-and-memory/ledger.md`, `docs/specs/2026-12-18-f08-actions-and-tools/ledger.md`, `docs/specs/2026-12-18-f08-actions-and-tools/spec.md`, `docs/specs/2026-12-18-f09-settings-and-policy/ledger.md`, `docs/specs/2026-12-18-f07-context-and-memory/tickets/14-a-folder-granted-at-a-permission-prompt-reaches-th.md`.
- Module names are the builder's choice (spec, "Left to the builder"). Which inline tests move with each seam is the builder's choice too, as long as the names stay.

## Open questions

None.
