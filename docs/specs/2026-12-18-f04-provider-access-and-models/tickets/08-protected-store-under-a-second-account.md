---
id: f04-provider-access-and-models/08
type: story
title: "The protected credential store refuses another Windows account"
status: ready-for-agent
blocked_by: []
covers: [R15]
areas: [access/credential-store]
size: S
risk: medium
human_gate: apply
runs: main-checkout
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: The protected credential store refuses another Windows account

## Outcome

A credential saved under one Windows account is not readable under a second account, and the store reports it as damaged and never as plaintext. Demo path: save a key, sign in to the second account, run `ryuzi auth status`.

## Why

Row R15 is partial: the DPAPI check under a second Windows account waits for the Windows Terminal certification (product-parity/D34). Spec: f04-provider-access-and-models R15.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a store file written under account A, when account B reads it, then Ryuzi reports an error naming the unreadable store and reads no plaintext. Verify: manual: steps, the output and the profile's file are in the pull request, run by a person who owns both accounts.
- [ ] AC2 The ledger row of R15 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS6 of the root spec for the protected store. The second account is a person's to provide, so the check is manual.

## Scope

Owns: access/credential-store.
Touches shared: none.
Out of scope: any change of the store's format (ADR 0010).

## Hints (may be stale)

The store is `crates/ryuzi-engine/src/adapters/output/credentials.rs`.

## Open questions

None.
