---
id: f04-provider-access-and-models/05
type: story
title: "Subscription OAuth variables and workload identity federation sign a run in"
status: ready-for-agent
blocked_by: []
covers: [R11, R12]
areas: [access/environment-sign-in]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: Subscription OAuth variables and workload identity federation sign a run in

## Outcome

A subscription OAuth token, refresh token and scopes given in the environment or by a file descriptor sign the run in, with the recorded wait after a 401 and the refresh lock, and workload identity federation and named configuration profiles authenticate requests. Demo path: set the variables, send a prompt to the recording endpoint and compare the requests with the fixtures.

## Why

Rows R11 and R12 are unmeasured: nothing records them, and Ryuzi reads none of the variables. Spec: f04-provider-access-and-models R11, R12.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the OAuth token variables, the file descriptor form, the 401 wait and the refresh lock is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 The reference's behaviour for workload identity federation and the named configuration profiles is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 Given the recordings, when Ryuzi runs with each form, then the requests and the exit status equal the recordings and no credential is shown or logged. Verify: a test per form at the recording endpoint compares its fixture.
- [ ] AC4 The ledger rows of R11 and R12 name the new tests as proof, and the gap says only what a live sign-in cannot prove. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint.

## Scope

Owns: access/environment-sign-in.
Touches shared: the credential chain (`crates/ryuzi-engine/src/application/chat`, new sources).
Out of scope: the bearer token and `apiKeyHelper` (02) and the cloud platforms (10).

## Open questions

None.
