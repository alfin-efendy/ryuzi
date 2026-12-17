---
id: f04-provider-access-and-models/03
type: story
title: "auth status names every key source as recorded"
status: ready-for-agent
blocked_by: [02]
covers: [R1]
areas: [access/auth-status]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: auth status names every key source as recorded

## Outcome

`auth status` and `auth status --json` equal the recordings for every credential source, including the bearer token and the `apiKeyHelper` key. Demo path: run `ryuzi auth status --json` with each credential and compare with the fixtures.

## Why

Row R1 is partial: `tests/fixtures/access/auth-token-and-key-helper.json` is compared by no test. Spec: f04-provider-access-and-models R1.

## Interfaces

Consumes (exists at this ticket's base):
- The source name that `auth status` reports for a bearer token or an `apiKeyHelper` key, as `tests/fixtures/access/auth-token-and-key-helper.json` records it (from 02)
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/access/auth-token-and-key-helper.json`, when `ryuzi auth status` runs with each recorded credential, then stdout and the exit status equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 The ledger row of R1 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider.

## Scope

Owns: access/auth-status.
Touches shared: `apps/cli/tests/cli_auth.rs` (new cases).
Out of scope: reading the credentials themselves (02).

## Open questions

None.
