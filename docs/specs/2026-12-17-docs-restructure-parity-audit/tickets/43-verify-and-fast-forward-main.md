---
id: docs-restructure-parity-audit/43
type: task
title: "Verify the rewritten documentation and fast-forward local main"
status: ready-for-agent
blocked_by: [25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42]
covers: [R23, R25, SC1, SC2, SC3, SC4, SC5]
areas: [cutover-verify]
size: S
risk: medium
human_gate: review
runs: main-checkout
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: Verify the rewritten documentation and fast-forward local main

## Outcome

The branch is rebased onto local `main`, the real `index.md` is written and committed, every check and the full test suite pass, the migration report is complete, and local `main` is fast-forwarded to the branch. Nothing is pushed. Demo path: `git log -1 main` shows the branch tip.

## Why

The gate before `main` changes. Spec: docs-restructure-parity-audit R23, R25, SC1 to SC5.

## Interfaces

Consumes (exists at this ticket's base):
- `make docs-check` (from 04)
- `make docs-index`: writes `index.md` in the root spec's folder from the specs, ledgers and tickets, and reads nothing outside the repository. (from 03)
- `migration\inventory.md` (from 02)
- The family mapping files `migration\fNN.md`, from tickets 07 to 21.
Produces: nothing another ticket builds against; 44 waits for the merge.

## Acceptance criteria

- [ ] AC1 On the branch tip, `make docs-check` exits 0, `spec.mjs check` passes on all 17 specs, and `tickets.mjs check` passes on all 16 ticket sets. Verify: the three commands.
- [ ] AC2 In the committed `index.md`, each family's counts per scope add up to its requirements, and its counts per state add up to its `in` and `own` requirements. Verify: a recount from the specs.
- [ ] AC3 An agent with a fresh context traces 30 items picked at random from the surface lists, each through one family's `surface.md`, `spec.md` and `ledger.md`. The report lists each item's requirement and scope, and for `in` or `own` items its state and open ticket. Verify: the report.
- [ ] AC4 Every inventory row has one mapping, the totals equal the inventory's count, and the commit message states the totals per family and per outcome. Verify: a recount and the commit message.
- [ ] AC5 `make test` passes on the branch tip with at least as many tests as `main` had at the rebase. Verify: the two test counts.
- [ ] AC6 Local `main` equals the branch tip, the old `main` is an ancestor of it, and no remote ref changed. Verify: `git rev-parse main docs/rewrite-specs`, `git merge-base --is-ancestor` and `git status -sb`.

## Test seam

The checks and the full test suite, run through the window-less test runner of `make test`.

## Scope

Owns: cutover-verify.
Touches shared: `index.md` of the root folder.
Out of scope: deleting `.scratch/` (44), pushing, rewriting history.

## Hints (may be stale)

- `make test` runs `tools/test/test.ps1` on Windows. Run it at below-normal priority, and open no window.
- The fast-forward runs in the main checkout: `git merge --ff-only docs/rewrite-specs` on `main`.

## Open questions

None.
