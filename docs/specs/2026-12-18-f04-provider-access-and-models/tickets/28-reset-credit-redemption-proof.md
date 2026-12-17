---
id: f04-provider-access-and-models/28
type: story
title: "A reset credit is redeemed after confirmation, proven live"
status: ready-for-agent
blocked_by: []
covers: [R52]
areas: [subscriptions/reset-credit-proof]
size: S
risk: medium
human_gate: apply
runs: main-checkout
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: A reset credit is redeemed after confirmation, proven live

## Outcome

A reset credit of a subscription account is redeemed only after confirmation, shown against the real service. Demo path: open `/usage`, confirm the redemption, and read the account's quota again.

## Why

Row R52 is partial: a live reset-credit redemption is not proven (ADR 0060). Spec: f04-provider-access-and-models R52.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given an account with a reset credit, when the user declines the confirmation, then nothing is redeemed. Verify: manual: the owner runs it with a real sign-in; steps and the redacted result are in the pull request.
- [ ] AC2 Given the same account, when the user confirms, then the credit is redeemed and the next read of the quota shows it. Verify: manual: the same run.
- [ ] AC3 The ledger row of R52 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS6 of the root spec. The redemption spends a real credit, so a person runs it (ADR 0060).

## Scope

Owns: subscriptions/reset-credit-proof.
Touches shared: none.
Out of scope: any change of the quota display (delivered).

## Open questions

None.
