---
id: engine-session-and-turn/06
type: task
title: "Move the sign-in tests and the usage credits out of conversation.rs"
status: ready-for-agent
blocked_by: []
covers: [R2, SC1, SC4, R21]
areas: [shell/conversation]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: Move the sign-in tests and the usage credits out of conversation.rs

## Outcome

This ticket moves two seams out of `apps/cli/src/adapters/input/tui/conversation.rs`, each into a module file of its own beside it: the test-only `mod sign_in`, into a test module file of its own with its test names unchanged; usage and plan credits. The program behaves as before, and every test keeps its name and its assertions. The next part of the split (07) starts from the smaller file.

## Why

Step 2 of the refactor: smaller files, so that the Session assembly and the Turn driver can move without a review of thousands of lines at once. Only the shell uses this file, and the compiler and the shell tests catch a wrong move. Spec: engine-session-and-turn R2, SC1, SC4, R21; Design, "Split seams".

## Interfaces

Consumes (exists at this ticket's base):
- `apps/cli/src/adapters/input/tui/conversation.rs` as at local main, with its existing submodules (existing).
Produces (exact, because 07 builds on it):
- `conversation.rs` with the seams of 06 and the tickets before it in module files of their own beside it. Every moved item keeps its name. An item used outside its new module takes the narrowest visibility that compiles (`pub(super)`, then `pub(crate)`), and nothing else about it changes. Callers change only their `use` lines and module paths.

## Acceptance criteria

- [ ] AC1 Given `conversation.rs` at this ticket's base, when the change lands, then each of these seams has a module file of its own beside it: the test-only `mod sign_in`, into a test module file of its own with its test names unchanged; usage and plan credits. `conversation.rs` defines none of the moved items. Each moved item keeps its name, and an item that was not `pub` is now at most `pub(crate)`, and only where a caller outside its new module needs it. Verify: `git diff --color-moved` shows the blocks as moved, the review of the diff finds no visibility wider than that, and a search of `conversation.rs` for the moved item names finds only `use` lines and module declarations.
- [ ] AC2 Given the inline tests that exercise the moved code, when the test list is printed before and after the change, then both lists hold the same test function names, and the moved tests appear under their new module path. Verify: `./tools/test/test.ps1 -p ryuzi --bins -- --list` before and after, compared.
- [ ] AC3 Given a ledger row or another document that cites a test this ticket moves as `<file>::<function>`, then it cites the new file, and `make docs-check` passes. Every approved spec or ticket set whose path or proof text this change edits is approved again in the same change, a spec with `spec.mjs approve` and a ticket set with `tickets.mjs approve` (R21, D45). Verify: `make docs-check`, a search of `docs/` for the old proof of each moved test finds none, and the `check` of each spec and ticket set the change edits reports no change after approval.

## Test seam

The existing tests guard this ticket: their names and assertions stay as they are (SC1), and only `use` lines and module paths change. The ticket test command of the epic's Binding constraints passes after the merge. No new test is needed.

## Scope

Owns: shell/conversation.
Touches shared: documents that cite the file, as Hints lists them.
Out of scope: any change of behaviour or of a name; any item made `pub` beyond the crate; the other seams of the file (07, 08, 09, 10); the test-only files the spec leaves whole.

## Hints (may be stale)

- The approximate line ranges of the seams are in `docs/specs/2026-12-18-engine-session-and-turn/research/files.md`. Where two ranges overlap, the spec's table "Split seams" names one seam.
- The existing `conversation/` submodules (`background`, `picker`, `summarize`) stay as they are.
- No ledger row cites a test of this file by its path.
- Documents that name the file (R21). A cited path stays valid, because the file stays; a sentence that says the file holds an item this ticket moves does not, and names the new module in the same change: `docs/adr/0063-open-a-session-and-drive-a-turn-in-one-engine.md`, `docs/adr/0069-revoke-a-chatgpt-subscription-sign-in-at-logout-and-always-delete-locally.md`.
- Module names are the builder's choice (spec, "Left to the builder"). Which inline tests move with each seam is the builder's choice too, as long as the names stay.

## Open questions

None.
