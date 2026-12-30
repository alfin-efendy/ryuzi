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

A reset credit of a ChatGPT (Codex) subscription account is redeemed only after confirmation, shown against the real service. Reset credits exist only for that account kind (ADR 0060). Demo path: open `/usage`, press `r`, press Enter at the credit, press Enter again at the question, and read the account's quota again.

## Why

Row R52 is partial: a live reset-credit redemption is not proven (ADR 0060), and every offline test of the redeem path runs against a scripted Provider. Spec: f04-provider-access-and-models R52.

## Interfaces

Consumes (exists at this ticket's base):
- The `/usage` panel's redeem steps and `ryuzi usage reset-credit PROVIDER --account LABEL` with `--confirm CHOICE` (existing, ADR 0060).
- The owner's existing live runner and the owner's real ChatGPT sign-in, which are outside the repository and outside this ticket's changes (AGENTS.md, Provider subscription work).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a ChatGPT account that has a reset credit, when the user presses `r` in `/usage` to open the choices, presses Enter to reach the question that names the account, and then presses Esc twice, then no credit is redeemed and the count after `Reset credits available:` is unchanged. Verify: manual: the owner runs it with the real sign-in; the steps and the redacted result are in the pull request.
- [ ] AC2 Given the same account, when the user presses `r`, presses Enter to reach the question that names the account, and presses Enter a second time, then the credit is redeemed, and the next read of the quota shows `Reset credits available:` one lower. Verify: manual: the same run, with the count read before and after in the pull request.
- [ ] AC3 The ledger row of R52 no longer has the gap about the live redemption, and the pull request records the run and its date. Verify: `make docs-check` prints no failure for the family folder's ledger, and the reviewer reads the pull request record against the row.

## Test seam

AS6 of the root spec. The redemption spends a real credit that cannot be undone, so a person runs it and chooses the credit (ADR 0060). Login does not authorize spending a reset credit (ADR 0017). When the owner's account has no reset credit, the run is a blocker and the ticket waits (root spec, AS6).

## Scope

Owns: subscriptions/reset-credit-proof.
Touches shared: none.
Out of scope: any change of the quota display or of the redeem steps (delivered), and the Claude and Antigravity accounts, which have no reset credit.

## Open questions

None.
