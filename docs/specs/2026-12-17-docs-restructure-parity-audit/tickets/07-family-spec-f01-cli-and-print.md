---
id: docs-restructure-parity-audit/07
type: story
title: "Write family spec f01-cli-and-print with its ledger and surface list"
status: ready-for-agent
blocked_by: [01, 02, 04, 06]
covers: [R3, R4, R5, R6, R7, R8, R10, R23]
areas: [family-f01]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: Write family spec f01-cli-and-print with its ledger and surface list

## Outcome

`docs/specs/<date>-f01-cli-and-print/` holds an approved `spec.md`, its `ledger.md`, `research/surface.md` and `research/verification.md`, beside the register parts from 06. Every reference item of family F01 leads to one requirement, and every requirement with scope `in` or `own` has a ledger row. Demo path: pick an item of `research/surface.md`, follow it to its row in `spec.md`, then to its ledger row and its proof.

## Why

One family of the parity source of truth. Spec: docs-restructure-parity-audit R3 to R8, R10, R23.

## Interfaces

Consumes (exists at this ticket's base):
- `make docs-check` (from 04)
- `research/register.md` in each family folder and in the root folder (from 06)
- `| <item> | <kind> | <reference evidence> | <requirement> |` (from 01)
- `migration\inventory.md` (from 02)
- The root spec's extraction method and family order (from 01).
Produces (exact, because ticket 25, 22 to 24, 40 and 41 build on it):
- `docs/specs/<date>-f01-cli-and-print/spec.md`: approved, with its requirement rows.
- `docs/specs/<date>-f01-cli-and-print/ledger.md`: one row per requirement with scope `in` or `own`. The ticket cells stay `—` until ticket 25 names the family's tickets.
- `migration\f01.md`: one row per inventory item of family F01, `| <item id> | <f01/R<n>, a requirement of another family, or the reason it was dropped> |`.

## Acceptance criteria

- [ ] AC1 `spec.mjs check` reports no error on the family spec, and `spec.mjs approve` has recorded the owner's name and the digest after the owner's yes to the file. Verify: `spec.mjs check` and the `approved` line.
- [ ] AC2 Every item that the root spec's extraction method returns for F01 is a row of `research/surface.md`, and the file ends with its completeness statement. Verify: rerun the method's searches and compare the counts.
- [ ] AC3 `make docs-check` prints no failure for a file of the family folder, with two exceptions: ledger rows whose ticket cell waits for ticket 25, and failures of checks 4 and 6 in the register and contract parts, which ticket 40 clears. Verify: the command's output, filtered by the folder's path.
- [ ] AC4 `research/verification.md` records a second agent's check of at least 20 rows, or of all rows when there are fewer, against the reference and the code, with each mismatch and its fix. Verify: the number of rows checked.
- [ ] AC5 Every inventory row of family F01 has a row in `migration\f01.md`. Verify: the two counts.
- [ ] AC6 The owner's verdict on this family as the sample for the other 14 is recorded in the change's description, with any change to the way the others are written. Verify: the description.

## Test seam

No test: a spec document, verified by `spec.mjs check`, `make docs-check` and the verification sample.

## Scope

Owns: family-f01.
Touches shared: none.
Out of scope: the family's tickets (25), the replacement of old ids in the register parts (40), the ADRs' `Spec` lines (22 to 24), any change of behaviour.

## Hints (may be stale)

- The survey's note for this family: `D:\Documents\repo\project\ryuzi\.agent-work\docs-restructure-parity-audit\research\ref-f01-f15.md`, with its `.detail.md` beside it. The old checklists: `D:\Documents\repo\project\ryuzi\.agent-work\docs-restructure-parity-audit\research\chk-*.md`.
- The reference modules are minified chunks under `D:\Documents\repo\reference\claude-code-2.1.337\modules\`. Search them with bounded patterns and never run the reference binary. Evidence folders: `D:\Documents\repo\reference\claude-code-2.1.337\evidence\`.
- The old tickets: `D:\Documents\repo\project\ryuzi\.scratch\`. Read them in place and never copy them into the worktree.
- The second agent of AC4 starts with a fresh context and reads only the family folder, the reference and the code.

## Open questions

None.
