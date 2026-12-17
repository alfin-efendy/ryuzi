---
id: f04-provider-access-and-models/24
type: story
title: "The beta variables add headers to the Provider's requests"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [access/beta-headers]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: The beta variables add headers to the Provider's requests

## Outcome

`--betas`, the beta variables and the custom header variable add headers to the Provider's requests as the reference does. Demo path: run with `--betas` and read the headers at the recording endpoint.

## Why

Row R40 is partial: Ryuzi reads neither beta variable. Spec: f04-provider-access-and-models R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each beta variable and the custom header variable is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each variable is set, then the request headers equal the recordings. Verify: a test per variable at the recording endpoint compares its fixture.
- [ ] AC3 The ledger row of R40 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint.

## Scope

Owns: access/beta-headers.
Touches shared: none.
Out of scope: the headers of the MCP client (F11).

## Open questions

None.
