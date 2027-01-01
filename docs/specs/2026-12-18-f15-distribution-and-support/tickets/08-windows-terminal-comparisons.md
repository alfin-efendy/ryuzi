---
id: f15-distribution-and-support/08
type: story
title: "Windows Terminal comparisons of the AS2 cases"
status: draft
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

Every AS2 case that was compared on conhost runs again in Windows Terminal, for the reference and for Ryuzi, and the two match, or the difference is an accepted identity difference. Demo path: the report with one row for each AS2 case.

## Why

R23 is `unmeasured`: every AS2 comparison runs on conhost until this certification (ADR 0001, product-parity/D12, product-parity/D33). Spec: f15-distribution-and-support R23.

## Interfaces

Consumes (exists at this ticket's base):
- `<command> <scenario.json> <new-output-dir>`, the harness command that runs a scenario in Windows Terminal and writes `steps.jsonl` and `result.json` (from 07).
- The AS2 cases: the scenario tests of the `terminal_*.rs` files in `apps/cli/tests/`, which a script counts on the day of the run, and the fixtures under `tests/fixtures/` that they compare (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the AS2 cases, when the reference build and Ryuzi run each one in Windows Terminal through the harness, then the report has one row for each case with the case's name, the fixture, the two `steps.jsonl` files and the result: equal, or different. Verify: the report lists every scenario test of the `terminal_*.rs` files, and a script that counts those tests finds no case missing.
- [ ] AC2 Given a row whose result is different, then the row names an accepted identity difference with its reason and its ADR (ADR 0003, ADR 0004, ADR 0037, or the deliberate difference that another accepted ADR records), or the case stays open in the ledger's gap. Verify: the report has no different row without an ADR number or an open mark.
- [ ] AC3 The ledger row of R23 is `delivered` with the report as proof when no case is open, and `partial` with the open cases named in the gap otherwise. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec in Windows Terminal.

## Scope

Owns: certification/wt-comparisons.
Touches shared: the AS2 cases of every family, read only.
Out of scope: the harness (ticket 07), further platforms (R24).

## Hints (may be stale)

Every run uses the quiet-run setup (no stolen focus, few runs at once). The stock harness of `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` starts the reference only through its own conhost terminal and only without a visible window, so the reference's runs in Windows Terminal need a ruling.

## Open questions

- The reference build may be started only through the stock harness, which has no Windows Terminal and opens no window. The ticket waits for how the reference runs in Windows Terminal.
- The AS2 cases of all families are many for one ticket of size M. The ticket waits for the answer on how it is split, for example by family, which needs new tickets in this set.
