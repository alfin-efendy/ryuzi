---
id: f04-provider-access-and-models/31
type: story
title: "Hold the deferred rows: cloud platforms, host credentials, gateway sign-in and the signed Model catalog"
status: draft
blocked_by: []
covers: [R17, R18, R19, R21, R31]
areas: [access/deferred-hosted]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: Hold the deferred rows: cloud platforms, host credentials, gateway sign-in and the signed Model catalog

## Outcome

Each deferred row of F04 has a ticket until its phase comes. Demo path: none until then. The rows are not one story, and each phase cuts its own tickets from them.

## Why

Two phases hold these rows. Spec: f04-provider-access-and-models R17, R18, R19, R21, R31.

- After the first release (product-parity/D52, spec D29): the cloud platforms. That is R17 (the platforms as Providers with their credentials, regions, endpoints, refresh scripts, `modelOverrides` and lists of older Models) and R18 (`/setup-bedrock` and `/setup-vertex`).
- The server and web-app phase (spec D4): a host supplies and refreshes the credential and the account's identity (R19), `auth login` signs in through an organization's gateway or through the identity provider that managed settings name with `inferenceIdpOidc` (R21), and a signed catalog document decides the offered Models (R31).

What the owner decided for the platforms on 2027-01-01: each platform becomes a Provider of its own, and history goes there only after the consent of ADR 0075.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the phase after the first release, when its work on the cloud platforms is cut, then R17 and R18 get tickets of their own, one for each platform at most, and the texts of the cancelled tickets 10 and 11 are read for their cases: the variables and recordings of each platform, the signature of a request, the scripts of an untrusted Workspace, and what the changelog changed up to 2.1.358. Verify: waits for that phase, which restates this criterion.
- [ ] AC2 Given Ryuzi's own hosts, when a host supplies a credential, a gateway signs a user in, or a signed catalog is read, then each behaves as the reference does. Verify: waits for the hosts spec of the server and web-app phase, which restates this criterion.

## Test seam

No test: a placeholder that holds the deferred rows until their phases.

## Edge cases to pin

- What other tickets leave to the platforms: the progress records of the refresh scripts (12), the lists of older Models of each platform (19), fast mode there (23), the retirement dates there (51), and the one-hour prompt cache on Bedrock (f07-context-and-memory R30).

## Scope

Owns: access/deferred-hosted.
Touches shared: none.
Out of scope: everything that the first release holds.

## Open questions

- The ticket waits for the two phases. Its criteria are restated when the work after the first release is cut, and when the hosts spec of the server and web-app phase is approved.
