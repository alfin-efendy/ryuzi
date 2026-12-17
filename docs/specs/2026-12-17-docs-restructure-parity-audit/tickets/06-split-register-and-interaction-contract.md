---
id: docs-restructure-parity-audit/06
type: task
title: "Split the register and the interaction contract verbatim into the family folders"
status: ready-for-agent
blocked_by: [01]
covers: [R3]
areas: [register-split]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: Split the register and the interaction contract verbatim into the family folders

## Outcome

Each of the 15 family folders exists and holds its part of `docs/plans/compatibility-register.md` as `research/register.md`. Where the old interaction contract describes the family, the folder also holds its part of `docs/plans/interaction-contract.md` as `research/interaction-contract.md`. Register text that belongs to no family goes to the root folder's `research/register.md`. Demo path: join the parts in the order the commit message lists, and compare the result with the old file.

## Why

The family specs cite their part of the register and the contract instead of copying it. Spec: docs-restructure-parity-audit R3, Design "What each old document becomes".

## Interfaces

Consumes (exists at this ticket's base):
- `docs/specs/<date>-product-parity/` (from 01)
- The family spec_ids of the epic's Binding constraints (existing, in the spec).
Produces (exact, because 07 to 21 and 40 build on it):
- `docs/specs/<date>-fNN-<slug>/`: the 15 family folders, dated on the day this ticket runs.
- `research/register.md` in each family folder and in the root folder.
- `research/interaction-contract.md` in each family folder that the old contract describes.

## Acceptance criteria

- [ ] AC1 Joining the register parts in the order that the commit message lists, with their line ranges, gives back `docs/plans/compatibility-register.md` as it is at commit `27278b0d`. Only relative link targets differ. Verify: a join-and-diff command, with its output in the change's description.
- [ ] AC2 The same holds for `docs/plans/interaction-contract.md` and its parts. Verify: the same command.
- [ ] AC3 Every block that opens with "**FNN entries" is in the `register.md` of family FNN. Verify: a search of each part for those lead lines.
- [ ] AC4 Every relative link target in the parts resolves from its new folder to the file it named before, except targets under `.scratch/`. Verify: a one-time command that resolves each relative target of the parts, with its output in the change's description.

## Test seam

No test: a verbatim split of documents, verified by the join-and-diff of AC1 and AC2.

## Scope

Owns: register-split.
Touches shared: none.
Out of scope: rewording, the replacement of old ids and old paths (40), the root spec's own text (01).

## Hints (may be stale)

- The register's body is cut by its lead lines "**FNN entries characterized ...". Its four top sections (product surfaces, CLI inventory map, slash-command map, the two rules of the body) belong to no single family.
- The contract's sections of 2026-12-17 name their subject in their titles.

## Open questions

None.
