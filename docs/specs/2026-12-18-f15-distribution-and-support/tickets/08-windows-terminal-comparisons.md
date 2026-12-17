---
id: f15-distribution-and-support/08
type: story
title: "Windows Terminal comparisons of the AS2 cases"
status: ready-for-agent
blocked_by: [07]
covers: [R23]
areas: [certification/wt-comparisons]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: Windows Terminal comparisons of the AS2 cases

## Outcome

Every AS2 comparison that ran on conhost runs again in Windows Terminal and matches the reference there, or the difference is an accepted identity difference. Demo path: the report with one cell per AS2 case.

## Why

R23 is `unmeasured`: every AS2 comparison runs on conhost until this certification (ADR 0001, product-parity/D12, product-parity/D33). Spec: f15-distribution-and-support R23.

## Interfaces

Consumes (exists at this ticket's base):
- The harness of ticket 07 (f15-distribution-and-support/07).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the AS2 cases of every family, when they run in Windows Terminal, then each cell result matches the reference's in Windows Terminal, or is listed as an accepted identity difference with its reason. Verify: the report has no unlisted difference.
- [ ] AC2 The ledger row of R23 has the state `delivered` with the report as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec in Windows Terminal.

## Scope

Owns: certification/wt-comparisons.
Touches shared: the AS2 cases of every family, read only.
Out of scope: the harness (ticket 07), further platforms (R24).

## Hints (may be stale)

Every run uses the quiet-run setup (no stolen focus, few runs at once).

## Open questions

None.
