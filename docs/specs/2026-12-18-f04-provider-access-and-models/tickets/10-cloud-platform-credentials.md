---
id: f04-provider-access-and-models/10
type: story
title: "The cloud platforms are selected by their variables and authenticate"
status: ready-for-agent
blocked_by: []
covers: [R17]
areas: [access/cloud-platforms]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: The cloud platforms are selected by their variables and authenticate

## Outcome

Amazon Bedrock, Bedrock Mantle, Anthropic on AWS, Google Vertex AI, Anthropic on Google Cloud and Microsoft Foundry are selected by their variables and authenticate with each platform's credentials, region, endpoint and refresh scripts. Demo path: set one platform variable and send a prompt to its recording endpoint.

## Why

Row R17 is unmeasured: nothing records the platforms, and Ryuzi reads none of their variables (spec D3). Spec: f04-provider-access-and-models R17.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because another ticket builds on it):
- The selection of a cloud platform by its variable and its credentials, region and endpoint, as the recordings hold them

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of the six platforms' selection variable, credentials, region, endpoint and refresh script is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when Ryuzi runs with each platform's variables, then the destination, the headers and the signing of the request equal the recordings and no credential is shown or logged. Verify: a test per platform at the recording endpoint compares its fixture.
- [ ] AC3 The ledger row of R17 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint.

## Scope

Owns: access/cloud-platforms.
Touches shared: the Provider registry (one entry per platform).
Out of scope: `/setup-bedrock` and `/setup-vertex` (11).

## Open questions

None.
