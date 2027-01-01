---
id: f04-provider-access-and-models/31
type: story
title: "Host credentials, gateway sign-in and the signed Model catalog"
status: draft
blocked_by: []
covers: [R19, R21, R31]
areas: [access/deferred-hosted]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: Host credentials, gateway sign-in and the signed Model catalog

## Outcome

A host supplies and refreshes the credential and the account's identity, `auth login` signs in through an organization's gateway or through the identity provider that managed settings name (`inferenceIdpOidc`), and a signed catalog document decides the offered Models. Demo path: none until the hosts spec of the server and web-app phase exists.

## Why

All three rows are deferred to the server and web-app phase (spec D4). Spec: f04-provider-access-and-models R19, R21, R31.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given Ryuzi's own hosts, when a host supplies a credential, a gateway signs a user in, or a signed catalog is read, then each behaves as the reference does. Verify: waits for the hosts spec of the server and web-app phase, which restates this criterion.

## Test seam

No test: a placeholder that holds the deferred rows until the hosts spec exists.

## Scope

Owns: access/deferred-hosted.
Touches shared: none.
Out of scope: everything before the server and web-app phase.

## Open questions

- The hosts spec of the server and web-app phase does not exist yet. This story is rewritten, and its criteria restated, when that spec is approved.
