---
id: f04-provider-access-and-models/10
type: story
title: "The cloud platforms are selected by their variables and authenticate"
status: draft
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

Row R17 is unmeasured: nothing records the platforms, and Ryuzi reads none of their variables (spec D3). The harness reaches loopback only and records no sign-in, so a credential chain that calls the platform's own sign-in, token or metadata service cannot be recorded. Spec: f04-provider-access-and-models R17.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because another ticket builds on it):
- The selection of a cloud platform by its variable and its credentials, region and endpoint, as the recordings hold them

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of the six platforms is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: its selection variable (`CLAUDE_CODE_USE_BEDROCK`, `CLAUDE_CODE_USE_MANTLE`, `CLAUDE_CODE_USE_ANTHROPIC_AWS`, `CLAUDE_CODE_USE_VERTEX`, `CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD` and `CLAUDE_CODE_USE_FOUNDRY`), a credential given by a variable (an access key and secret, a session token, `AWS_BEARER_TOKEN_BEDROCK`, `ANTHROPIC_AWS_API_KEY`, `ANTHROPIC_FOUNDRY_API_KEY`), its region and endpoint variables, the `CLAUDE_CODE_SKIP_*_AUTH` variables, and the refresh settings `awsAuthRefresh`, `awsCredentialExport` and `gcpAuthRefresh`. The refresh scripts run through the shell, so those cases may have to run outside the sandbox (`stock/TASK-HEADER.md`). Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when Ryuzi runs with each platform's variables, then the destination, the headers and the structure of the signature equal the recordings. For a request signed with AWS Signature Version 4 that means the algorithm, the credential scope (the date, the region and the service), the signed header names and the session token header, and the test recomputes the signature from the request that arrived and the dummy secret. The recorded signature value is not compared, because it covers a body whose prose is Ryuzi's own (ADR 0025, ADR 0079). The product variables take Ryuzi's names (ADR 0004): `RYUZI_USE_BEDROCK` for `CLAUDE_CODE_USE_BEDROCK` and likewise for the other five and the `CLAUDE_CODE_SKIP_*_AUTH` variables. The `ANTHROPIC_*`, `AWS_*`, `GOOGLE_*`, `CLOUDSDK_*` and `AZURE_*` variables keep their names. No credential is shown, logged or written to the Session record. Verify: a test per platform at the recording endpoint compares its fixture and recomputes the signature.
- [ ] AC3 Given an untrusted Workspace whose project or local settings file holds `awsAuthRefresh`, `awsCredentialExport` or `gcpAuthRefresh`, when `ryuzi -p` runs, then the script does not run and one stderr line names the key and the file (ADR 0006). Verify: a test in print mode with a log beside each script.
- [ ] AC4 The ledger row of R17 names the new tests as proof, and the gap says only what a live platform account cannot prove: the credential chains that call a platform's own sign-in, token or metadata service. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint. A request's body holds prose that is Ryuzi's own wording (ADR 0025, ADR 0079), so a test compares the functional part of the body.

## Scope

Owns: access/cloud-platforms.
Touches shared: the Provider registry (one entry per platform).
Out of scope: `/setup-bedrock` and `/setup-vertex` (11), and the live credential chains of AC4.

## Open questions

- How a platform is a Provider of Ryuzi: its ID and name (the `<provider-id>::<model-id>` form, the `id` of its `auth status` entry), whether `ANTHROPIC_MODEL` and the aliases resolve to it while its variable is set, and where its Model IDs come from, since Ryuzi invents no Model ID (spec, anti-goal). No ADR decides it. A platform that is a different destination also needs the consent of ADR 0075 before history reaches it.
- Whether six platforms are one ticket of size M. Each has its own credential, region, endpoint and signing.
