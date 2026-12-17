---
id: f04-provider-access-and-models/09
type: story
title: "Managed settings and variables restrict sign-in"
status: ready-for-agent
blocked_by: []
covers: [R16]
areas: [access/managed-restrictions]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: Managed settings and variables restrict sign-in

## Outcome

A forced login method, required organizations, the allowed API Providers and the disabled `/login` and `/logout` restrict sign-in as the reference does. Demo path: set `forceLoginMethod` and open `/login`.

## Why

Row R16 is unmeasured: nothing records these restrictions, and Ryuzi accepts `forceLoginMethod`, `forceLoginOrgUUID` and `allowedProviders` as known keys only. Spec: f04-provider-access-and-models R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each restriction (forced login method, required organizations, allowed API Providers, disabled `/login` and `/logout`) is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each restriction is set, then the Login panel, `auth login` and the refusals equal the recordings. Verify: a test per restriction at the terminal and executable seams compares its fixture.
- [ ] AC3 The ledger row of R16 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. `auth login` is observed at AS1.

## Scope

Owns: access/managed-restrictions.
Touches shared: the settings reader (`crates/ryuzi-engine/src/adapters/output/settings.rs`, key reads).
Out of scope: the settings sources and policy (F09).

## Open questions

None.
