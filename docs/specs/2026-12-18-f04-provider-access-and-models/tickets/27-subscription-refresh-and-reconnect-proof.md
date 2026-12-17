---
id: f04-provider-access-and-models/27
type: story
title: "A subscription account refreshes after expiry and reconnects, proven live"
status: ready-for-agent
blocked_by: []
covers: [R47]
areas: [subscriptions/refresh-proof]
size: S
risk: medium
human_gate: apply
runs: main-checkout
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: A subscription account refreshes after expiry and reconnects, proven live

## Outcome

A saved subscription account refreshes its token after expiry and reconnects, shown against the real sign-in service. Demo path: expire the saved token, send one prompt, and read the reply.

## Why

Row R47 is partial: a live refresh after expiry and a reconnect of a subscription account are not proven. Spec: f04-provider-access-and-models R47.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a saved subscription account whose token has expired, when one prompt is sent, then the account refreshes and the prompt gets a reply, with no credential shown. Verify: manual: the owner runs it with a real sign-in (`live\run-ryuzi.ps1`); steps and the redacted result are in the pull request.
- [ ] AC2 Given a signed-out subscription account, when it is connected again, then login succeeds and one prompt gets a reply. Verify: manual: the same run.
- [ ] AC3 The ledger row of R47 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS6 of the root spec. A subscription sign-in is proven live only until login succeeds and one prompt gets a reply (ADR 0014); a person with the sign-in runs it.

## Scope

Owns: subscriptions/refresh-proof.
Touches shared: none.
Out of scope: a change of the sign-in flows (ADR 0014).

## Open questions

None.
