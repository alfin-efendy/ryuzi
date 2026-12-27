---
id: f04-provider-access-and-models/46
type: story
title: "Go on with another saved account at a limit, and pause when all are used up"
status: ready
blocked_by: []
covers: [R68]
areas: [access/account-limits]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 46: Go on with another saved account at a limit, and pause when all are used up

## Outcome

Demo path: With two saved accounts of one Provider and the switch on, start background agents and let the first account reach its limit. One line names the move and the agents end with their results.

## Why

Nine background agents ended at once at one account's five-hour limit, although two more accounts were connected. Spec: f04-provider-access-and-models R68 (ADR 0101).

## Interfaces

Consumes (exists at this ticket's base):
- The remembered limits and the levels a Combo reads (R51, ADR 0062).
- The account panel of `/connect` (R46, ADR 0061).
Produces (exact):
- `switchAccountAtLimit` in the user's `settings.json`, the move and the pause of R68.

## Acceptance criteria

- [ ] AC1 Each of the six parts of R68 has a test that fails without it. Verify: the proofs of its ledger row.
- [ ] AC2 No request reaches another Provider, and no Combo changes. Verify: the same row and the Combo tests.
- [ ] AC3 The R68 ledger row names the proof. Verify: `make docs-index` and `make docs-check`.

## Test seam

Offline. AS1 and AS2 with AS3 loopback Providers, one for each account, and a clock the test sets. No real account.

## Scope

Owns: access/account-limits.
Touches shared: the dispatch of every request outside a Combo, the account panel, the running Turn's state row.
Out of scope: `autoContinueAtUsageLimit` (R54), and any change to a Combo.

## Open questions

None.
