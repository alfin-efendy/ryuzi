---
id: docs-restructure-parity-audit/22
type: task
title: "Restructure ADRs 0001 to 0023 into the new form"
status: ready-for-agent
blocked_by: [05, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21]
covers: [R11, R12, R13, R14]
areas: [adr-batch-1]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: Restructure ADRs 0001 to 0023 into the new form

## Outcome

ADRs 0001 to 0023 have the lines and sections of the spec's ADR form. Every sentence of the old text has moved into a section and none is reworded. An old ticket id or old path is replaced by a requirement, a ticket or plain words. Demo path: open an ADR of the batch and follow its `Spec` line to the family row it decides.

## Why

One third of the ADR restructure. Spec: docs-restructure-parity-audit R11, R12, R13, R14, Design "ADR form".

## Interfaces

Consumes (exists at this ticket's base):
- `make docs-check` (from 04)
- `make docs-compare-adrs BASE=<commit>` (from 05)
- The approved family specs and their requirement ids, from tickets 07 to 21.
Produces (exact, because 42 builds on it):
- `docs/adr/0011-tools-clearances-records-and-raw-captures.md` in the new form, with `Amended by: none` unless its old text names an amendment.

## Acceptance criteria

- [ ] AC1 `make docs-check` prints no failure of check 5 for an ADR of the batch. Verify: the command's output, filtered by the batch's files.
- [ ] AC2 `make docs-compare-adrs BASE=74b054fb` reports no missing value for an ADR of the batch, apart from expected replacements. Verify: its output in the change's description.
- [ ] AC3 `make docs-check` prints no failure of check 6 for an ADR of the batch. Each replacement names a requirement or a ticket in the citation forms, or reads as plain words when it was only history. Verify: the command's output, and the review of the diff.
- [ ] AC4 Each ADR whose old text has no `Kind:` line has a `Kind` that ends with `(agent's call)`, and the change's description lists those ADRs. Verify: a search for the marker.
- [ ] AC5 ADR 0020 keeps the sentence that starts with "The line is `", and the test of `tests/print.rs` that reads it passes. Verify: `make test ARGS="--test print"`.

## Test seam

`make docs-check` and the one-time comparison. The test of `tests/print.rs` that reads ADR 0020 guards that record.

## Scope

Owns: adr-batch-1, the files of ADRs 0001 to 0023.
Touches shared: none.
Out of scope: ADR 0070 and the links it adds to ADRs 0011 and 0029 (42), rewording, new decisions.

## Hints (may be stale)

- The survey's note on the ADRs: `D:\Documents\repo\project\ryuzi\.agent-work\docs-restructure-parity-audit\research\fmt-adr.md`, with its `.detail.md`.
- The base commit of the branch is `74b054fb`.

## Open questions

None.
