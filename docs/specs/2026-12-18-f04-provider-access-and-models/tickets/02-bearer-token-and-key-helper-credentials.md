---
id: f04-provider-access-and-models/02
type: story
title: "A bearer token and an apiKeyHelper script authenticate requests"
status: ready-for-agent
blocked_by: []
covers: [R10]
areas: [access/token-and-helper]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: A bearer token and an apiKeyHelper script authenticate requests

## Outcome

A bearer token from the environment and a key from an `apiKeyHelper` script authenticate the Provider requests, and `auth status` names their source, never the credential. Demo path: set the token variable, run `ryuzi auth status`, and compare the output with `tests/fixtures/access/auth-token-and-key-helper.json`.

## Why

Row R10 is measured: the fixture records both credentials, and Ryuzi reads neither. Spec: f04-provider-access-and-models R10.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because another ticket builds on it):
- The source name that `auth status` reports for a bearer token or an `apiKeyHelper` key, as `tests/fixtures/access/auth-token-and-key-helper.json` records it

## Acceptance criteria

- [ ] AC1 Given the recorded bearer token variable, when a prompt is sent, then the request carries the credential as recorded and no credential reaches a log, a record or the screen. Verify: a test at the recording endpoint compares the request headers with the fixture.
- [ ] AC2 Given an `apiKeyHelper` script in the settings, when a prompt is sent, then the key the script prints authenticates the request, as recorded. Verify: a test at the recording endpoint with a script that prints a known key.
- [ ] AC3 Given either credential, when `ryuzi auth status` runs, then the output names its source as the fixture records, and never prints the credential. Verify: a test at the executable seam compares the bytes with the fixture.
- [ ] AC4 The ledger row of R10 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint. The `auth status` output is observed at AS1.

## Scope

Owns: access/token-and-helper.
Touches shared: the credential chain (`crates/ryuzi-engine/src/application/chat`, one new source).
Out of scope: the OAuth token variables and federation (05) and the cloud platforms (10).

## Open questions

None.
