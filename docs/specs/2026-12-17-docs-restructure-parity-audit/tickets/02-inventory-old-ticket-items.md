---
id: docs-restructure-parity-audit/02
type: task
title: "Inventory the items of the old tickets before the migration"
status: ready-for-agent
blocked_by: []
covers: [R23]
areas: [migration-inventory]
size: S
risk: low
human_gate: review
runs: main-checkout
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Inventory the items of the old tickets before the migration

## Outcome

`D:\Documents\repo\project\ryuzi\.agent-work\docs-restructure-parity-audit\migration\inventory.md` lists every item of every old ticket in `.scratch/`, counted as R23 says, with the family it most likely belongs to. `D:\Documents\repo\project\ryuzi\.agent-work\docs-restructure-parity-audit\migration\scratch-files.md` lists every file under `.scratch/` with its SHA-256. Nothing is committed. Demo path: recount the Delivery boxes of the old tickets and compare with the inventory's total.

## Why

The count that SC3 compares against, frozen before any family maps its items. Spec: docs-restructure-parity-audit R23, SC3.

## Interfaces

Consumes (exists at this ticket's base):
- The old tickets under `D:\Documents\repo\project\ryuzi\.scratch\` (existing, untracked).
Produces (exact, because 07 to 21 and 43 build on it):
- `migration\inventory.md`: one row per item, `| <item id> | <old ticket file> | <Delivery box text, or whole ticket> | <family FNN> |`, where the item id is `<old ticket id>#<n>`.
- `migration\scratch-files.md`: one row per file, `| <path under .scratch> | <SHA-256> |`.

## Acceptance criteria

- [ ] AC1 The number of inventory rows equals the number of Delivery boxes plus the number of old tickets without a Delivery section, as a second, independent count gives it. Verify: both counts in the ticket's report.
- [ ] AC2 Every file under `.scratch/` has one row in `scratch-files.md`, and its SHA-256 recomputed gives the same value. Verify: a recount command.
- [ ] AC3 Every inventory row names one of the 15 families. Verify: the number of rows without a family is 0.

## Test seam

No test: an uncommitted inventory, verified by the recounts.

## Scope

Owns: migration-inventory.
Touches shared: none.
Out of scope: mapping items to requirements (07 to 21), changing anything under `.scratch/`.

## Hints (may be stale)

- The old checklists were read by the survey: `D:\Documents\repo\project\ryuzi\.agent-work\docs-restructure-parity-audit\research\chk-*.md` and `02-chk-method.md`.

## Open questions

None.
