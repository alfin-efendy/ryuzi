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

A saved subscription account refreshes its token after expiry and reconnects after a sign-out, shown against the real sign-in service of each subscription Provider the owner authorizes for the run (Claude, ChatGPT, Antigravity). Demo path: with the owner's real sign-in, let the saved access token pass its expiry, send one prompt, and read the reply.

## Why

Row R47 is partial: a live refresh after expiry and a reconnect of a subscription account are not proven. The offline tests cover the refresh and the credential round trip. Spec: f04-provider-access-and-models R47.

## Interfaces

Consumes (exists at this ticket's base):
- The sign-in, the refresh under lock and the protected credential store of the three subscription Providers (existing, with the offline tests the ledger row cites).
- The owner's existing live runner and real sign-ins, which are outside the repository and outside this ticket's changes (AGENTS.md, Provider subscription work).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a saved account of a subscription Provider whose access token has passed its stored expiry, when one synthetic prompt is sent to the cheapest Model of that Provider, then the account refreshes, the prompt gets a reply, and no token, key or account ID appears on the screen, in a log or in a Session record. The owner lets the token run out, because no Ryuzi command edits it. Verify: manual: the owner runs it with the real sign-in; the steps and the redacted result for each Provider run are in the pull request.
- [ ] AC2 Given the same account signed out, when it is connected again with the Provider's sign-in, then login succeeds and one synthetic prompt gets a reply. Verify: manual: the same run, with the same record in the pull request.
- [ ] AC3 The pull request names each Provider run and each Provider the owner left out. The ledger row of R47 no longer has the gap about the live refresh and reconnect, and its state is `delivered` when every one of the three was run, and otherwise `partial` with a gap that names the Providers not run. Verify: `make docs-check` prints no failure for the family folder's ledger, and the reviewer reads the pull request record against the row.

## Test seam

AS6 of the root spec. A subscription sign-in is proven live only until login succeeds and one prompt gets a reply (ADR 0014, ADR 0017). A person with the sign-in runs it. Login does not authorize spending a reset credit (ADR 0017).

## Scope

Owns: subscriptions/refresh-proof.
Touches shared: none.
Out of scope: a change of the sign-in flows (ADR 0014), the Claude subscription warning (delivered), OpenCode Free (it has no sign-in), and the reset credit (28).

## Open questions

None.
