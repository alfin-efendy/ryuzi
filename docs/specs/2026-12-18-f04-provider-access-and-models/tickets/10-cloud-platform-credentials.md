---
id: f04-provider-access-and-models/10
type: story
title: "The cloud platforms are selected by their variables and authenticate"
status: draft
blocked_by: []
covers: [R17, R28]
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

Row R17 is unmeasured: nothing records the platforms, and Ryuzi reads none of their variables (spec D3). The harness reaches loopback only and records no sign-in, so a credential chain that calls the platform's own sign-in, token or metadata service cannot be recorded. Spec: f04-provider-access-and-models R17, and the key `modelOverrides` of R28, which maps an Anthropic Model ID to a platform's.

The variables are the items that `research/surface.md` gives to R17: each platform's base URL, resource, project, location, workspace and region variables, `ANTHROPIC_SMALL_FAST_MODEL_AWS_REGION`, `ANTHROPIC_BEDROCK_SERVICE_TIER`, the two Bedrock content-type switches, the `VERTEX_REGION_CLAUDE_*` variables with one name for each Model, and the credential chains of AWS, Google and Azure.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because another ticket builds on it):
- The selection of a cloud platform by its variable and its credentials, region and endpoint, as the recordings hold them

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of the six platforms is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: its selection variable (`CLAUDE_CODE_USE_BEDROCK`, `CLAUDE_CODE_USE_MANTLE`, `CLAUDE_CODE_USE_ANTHROPIC_AWS`, `CLAUDE_CODE_USE_VERTEX`, `CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD` and `CLAUDE_CODE_USE_FOUNDRY`), a credential given by a variable (an access key and secret, a session token, `AWS_BEARER_TOKEN_BEDROCK`, `ANTHROPIC_AWS_API_KEY`, `ANTHROPIC_FOUNDRY_API_KEY`), its region and endpoint variables, the other variables of R17 in `research/surface.md` that change a request at the harness, the `CLAUDE_CODE_SKIP_*_AUTH` variables, and the refresh settings `awsAuthRefresh`, `awsCredentialExport` and `gcpAuthRefresh`. The refresh scripts run through the shell, so those cases may have to run outside the sandbox (`stock/TASK-HEADER.md`). The fixtures list every item of R17 with the case that shows it, or with the reason why the harness cannot show it. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when Ryuzi runs with each platform's variables, then the destination, the headers and the structure of the signature equal the recordings. For a request signed with AWS Signature Version 4 that means the algorithm, the credential scope (the date, the region and the service), the signed header names and the session token header, and the test recomputes the signature from the request that arrived and the dummy secret. The recorded signature value is not compared, because it covers a body whose prose is Ryuzi's own (ADR 0025, ADR 0079). The product variables take Ryuzi's names (ADR 0004): `RYUZI_USE_BEDROCK` for `CLAUDE_CODE_USE_BEDROCK` and likewise for the other five and the `CLAUDE_CODE_SKIP_*_AUTH` variables. The `ANTHROPIC_*`, `AWS_*`, `GOOGLE_*`, `CLOUDSDK_*` and `AZURE_*` variables keep their names. No credential is shown, logged or written to the Session record. Verify: a test per platform at the recording endpoint compares its fixture and recomputes the signature.
- [ ] AC3 Given an untrusted Workspace whose project or local settings file holds `awsAuthRefresh`, `awsCredentialExport` or `gcpAuthRefresh`, when `ryuzi -p` runs, then the script does not run and one stderr line names the key and the file (ADR 0006). Verify: a test in print mode with a log beside each script.
- [ ] AC4 Given `modelOverrides` and a selected platform, then the request carries the platform's Model ID in place of the Anthropic ID, as recorded. Verify: a test at the recording endpoint compares the fixture.
- [ ] AC5 The ledger row of R17 names the new tests as proof, and the gap says only what a live platform account cannot prove: the credential chains that call a platform's own sign-in, token or metadata service. The ledger row of R28 loses `modelOverrides` from its gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint. A request's body holds prose that is Ryuzi's own wording (ADR 0025, ADR 0079), so a test compares the functional part of the body.

## Edge cases to pin

What the changelog changes for the platforms after 2.1.337. Each is measured on 2.1.358 with AC1, and where a platform's own service decides, the gap of AC5 names it:

- Models: no Opus 5.6 and Sonnet 5.6 on Bedrock Mantle, Sonnet 5.6 as the default on Foundry, 5.6 as the newest Opus and Sonnet on Vertex and most Bedrock regions, and an older one where a region has no 5.6 profile (2.1.354). `sonnet` and `opusplan` mean Sonnet 5.6 in most Bedrock regions and on Anthropic on AWS, where the to-do tools are then off unless `CLAUDE_CODE_ENABLE_TODO_TOOLS=1` keeps them (2.1.354). Haiku 5.5 on Bedrock, Vertex and Foundry (2.1.339). A dated Model ID works on Foundry when the deployment has its default name (2.1.348).
- Regions: `ANTHROPIC_BEDROCK_REGION_PREFIX=global` moves every Model to the global profile, a full ID goes there when the region has no profile, and `modelOverrides` keeps it in the region. Vertex uses the region set for 5.5 for the 5.6 Models unless `VERTEX_REGION_CLAUDE_5_6_OPUS` or `VERTEX_REGION_CLAUDE_5_6_SONNET` is set (2.1.354). A warning tells of region settings that do not fit the Model, and of Model settings of which only some have `[1m]` (2.1.345).
- The offer of a newer Model keeps the region and does not come back when project settings pin the Model (2.1.354).
- `/model` lists versions older than a pinned one (2.1.345) and does not leave the user on a Model that the account cannot use (2.1.345).
- Requests: one more beta header on Bedrock and Vertex, which `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS` drops with the others (2.1.347). Tools still work where Bedrock refuses `eager_input_streaming` (2.1.346). The custom header `anthropic-user-profile-id` goes into the body on Bedrock (2.1.348). A long reply on Foundry and Vertex is not cut after five minutes while the server still sends pings (2.1.354).
- `CLAUDE_CODE_GOOGLE_CREDENTIAL_HOSTS` allows the host of a token service that a Google credential file names (2.1.341).
- Fast mode: Opus 5.6 on Vertex and on Anthropic on Google Cloud, where `/fast` and `fastMode` in `--settings` move to Opus 5.6 (2.1.354), with standard speed when the platform refuses it (2.1.352).

## Scope

Owns: access/cloud-platforms.
Touches shared: the Provider registry (one entry per platform).
Out of scope: `/setup-bedrock` and `/setup-vertex` (11), the live credential chains of AC5, the step down to an older Model (19), and fast mode on Anthropic's own API (23).

## Open questions

- How a platform is a Provider of Ryuzi: its ID and name (the `<provider-id>::<model-id>` form, the `id` of its `auth status` entry), whether `ANTHROPIC_MODEL` and the aliases resolve to it while its variable is set, and where its Model IDs come from, since Ryuzi invents no Model ID (spec, anti-goal). No ADR decides it. A platform that is a different destination also needs the consent of ADR 0075 before history reaches it.
- Whether six platforms are one ticket of size M. Each has its own credential, region, endpoint and signing.
