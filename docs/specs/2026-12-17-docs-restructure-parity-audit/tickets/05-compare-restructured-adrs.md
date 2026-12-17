---
id: docs-restructure-parity-audit/05
type: task
title: "Compare each restructured ADR with its text at the base commit"
status: ready-for-agent
blocked_by: [04]
covers: [R12]
areas: [docs-check/adr-compare]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: Compare each restructured ADR with its text at the base commit

## Outcome

`make docs-compare-adrs BASE=<commit>` lists, for each ADR, the values of its text at that commit that its current text lacks. Values that hold an old ticket id or an old path are listed apart, as expected replacements. Demo path: move a sentence of a test ADR to another section and drop one number; the command lists only that number.

## Why

The one-time check of R12, which 22 to 24 run and hand to their reviewer. It stays outside `make docs-check`. Spec: docs-restructure-parity-audit R12, Design "The check command", Testing decisions.

## Interfaces

Consumes (exists at this ticket's base):
- `make docs-check` (from 04)
Produces (exact, because 22 to 24 build on it):
- `make docs-compare-adrs BASE=<commit>`: prints one block per ADR with a missing value, lists expected replacements apart, and exits 0 only when no ADR lacks a value other than an expected replacement.

## Acceptance criteria

- [ ] AC1 Given an ADR whose text at the base holds `--print`, the number 42 and a link to `0009-x.md`, and whose current text lacks 42, then the command lists 42 under that ADR and exits non-zero. Verify: test on a temporary git repository.
- [ ] AC2 Given a current text that replaced `P12` and a link into `.scratch/`, then both are in the list of replacements and the command exits 0. Verify: test on a temporary git repository.
- [ ] AC3 Given an ADR whose sentences moved between sections and whose values all stayed, then the command reports nothing for it. Verify: test on a temporary git repository.
- [ ] AC4 The values compared are numbers, texts in backticks, link targets and evidence ids. Verify: test with one value of each kind missing.

## Test seam

The command line of `tools/docs-check`, on temporary git repositories made by the tests.

## Scope

Owns: docs-check/adr-compare.
Touches shared: the Makefile (one target).
Out of scope: changing any ADR (22 to 24), adding the comparison to `make docs-check`.

## Open questions

None.
