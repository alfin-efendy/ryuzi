---
id: f15-distribution-and-support/07
type: story
title: "A harness that drives Windows Terminal"
status: ready-for-agent
blocked_by: []
covers: [R23]
areas: [certification/wt-harness]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: A harness that drives Windows Terminal

## Outcome

A harness starts the pinned reference build and Ryuzi inside Windows Terminal itself, sends keys and reads each screen. Ticket 08 runs the AS2 cases with it. Demo path: the harness's test on a trivial program.

## Why

R23 is `unmeasured` and this is its first half: every AS2 comparison runs on conhost until this certification (ADR 0001, product-parity/D12, product-parity/D33). Spec: f15-distribution-and-support R23.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- The harness's command to run one AS2 case in Windows Terminal, which ticket 08 uses.

## Acceptance criteria

- [ ] AC1 Given Windows Terminal, when the harness starts the pinned reference build and Ryuzi in it, then it sends keys and reads the screen of each, without a window that steals focus. Verify: the harness's own test on a trivial program.
- [ ] AC2 Given a Windows Terminal that sets `WT_SESSION` and one that does not, when the harness starts a program in each, then it reports which it got. Verify: the harness's own test.

## Test seam

AS2 of the root spec in Windows Terminal, and AS6 for the harness on the account.

## Edge cases to pin

- The `WT_SESSION` variable that the reference reads, and a terminal that does not set it.
- A window size smaller than the layout needs.

## Scope

Owns: certification/wt-harness.
Touches shared: none.
Out of scope: running the cases (ticket 08), further platforms (R24).

## Hints (may be stale)

The reference evidence is `chunk-8ztk2q1k.js`. The measuring rules of `AGENTS.md` apply, and every run uses the quiet-run setup (no stolen focus, few runs at once).

## Open questions

None.
