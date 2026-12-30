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

A credential saved under one Windows account is not readable under a second account, and the store reports an error that names the store file and never reads the credential as plaintext. Demo path: save a key under account A in a folder both accounts can read, then run `ryuzi auth status` under account B with the same folder.

## Why

Row R15 is partial: the DPAPI check under a second Windows account waits for the Windows Terminal certification (product-parity/D34). A person who owns two Windows accounts carries it out, because no agent has a second account. Spec: f04-provider-access-and-models R15.

## Interfaces

Consumes (exists at this ticket's base):
- The protected store and its tests (existing): a damaged or moved entry is an error whose text starts with the file's path and never reads as plaintext (`a_damaged_or_moved_saved_key_is_an_error_and_never_read_as_plaintext`).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `credentials.json` written under account A in a folder that account B can read, selected for both runs with `RYUZI_CONFIG_DIR` (ADR 0004), when account B runs `ryuzi auth status`, then the Anthropic entry carries an `error` whose text names that `credentials.json`, the entry is not logged in, no part of the saved key is printed, and the exit status is 1. Verify: manual: a person who owns both accounts runs an `#[ignore]` test of the store under account B against the file of account A. The test is named in the ledger row of R15, and the pull request holds the steps, the output of `auth status` and the file's bytes with the encrypted value shortened.
- [ ] AC2 The ledger row of R15 names the new test as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS6 of the root spec for the protected store. The second account is a person's to provide, so the check is manual, and the test of AC1 is the record of it.

## Scope

Owns: access/credential-store.
Touches shared: none.
Out of scope: any change of the store's format (ADR 0010, ADR 0002), and any credential of an account other than the two test accounts.

## Hints (may be stale)

The store is `crates/ryuzi-engine/src/adapters/output/credentials.rs`. `StoreError` there is built from the file path and the cause. `auth status` shows a store error as the entry's `error` member (`apps/cli/src/adapters/input/cli.rs`).

## Open questions

None.
