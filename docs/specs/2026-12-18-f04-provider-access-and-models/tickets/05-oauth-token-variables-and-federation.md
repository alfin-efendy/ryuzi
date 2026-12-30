---
id: f04-provider-access-and-models/05
type: story
title: "Subscription OAuth variables and workload identity federation sign a run in"
status: draft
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

Rows R11 and R12 are unmeasured: nothing records them, and Ryuzi reads none of the variables. The harness reaches loopback only and records no sign-in, so each recording ends where the reference would call the vendor's token service. Spec: f04-provider-access-and-models R11, R12.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `CLAUDE_CODE_OAUTH_TOKEN` alone, with `CLAUDE_CODE_OAUTH_REFRESH_TOKEN` and `CLAUDE_CODE_OAUTH_SCOPES`, for a 401 answer with `CLAUDE_CODE_OAUTH_401_WAIT_MS` set to a short value, and with `CLAUDE_CODE_DISABLE_AUTH_REFRESH_LOCK`, is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. The fixture records the request headers, the wait as a range, the lock file the reference writes and the point where it would reach the vendor's token service. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 The reference's behaviour for `CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR` is recorded in the same way when the harness can hand an open descriptor to the process. When it cannot, the fixture says so, and the ledger gap of R11 names the descriptor form. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 The reference's behaviour for workload identity federation (`ANTHROPIC_FEDERATION_RULE_ID`, `ANTHROPIC_ORGANIZATION_ID`, `ANTHROPIC_WORKSPACE_ID` and `ANTHROPIC_IDENTITY_TOKEN_FILE`) is recorded in the same way, up to the point where it would call the vendor's token service. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given the recordings, when Ryuzi runs with each recorded form, then the requests it sends before the vendor's token service equal the recordings in their headers, the waits fall in the recorded ranges, and the exit status is the same. The product variables take Ryuzi's names (ADR 0004): `RYUZI_OAUTH_TOKEN`, `RYUZI_OAUTH_REFRESH_TOKEN`, `RYUZI_OAUTH_SCOPES`, `RYUZI_OAUTH_TOKEN_FILE_DESCRIPTOR`, `RYUZI_OAUTH_401_WAIT_MS` and `RYUZI_DISABLE_AUTH_REFRESH_LOCK`, and the `ANTHROPIC_*` variables keep theirs. No credential is shown, logged or written to the Session record. Verify: a test per form at the recording endpoint compares its fixture, with the Ryuzi names set in place of the recorded ones.
- [ ] AC5 The ledger rows of R11 and R12 name the new tests as proof, and each gap says only what a live sign-in or a live federation exchange cannot prove. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint. A request's body holds prose that is Ryuzi's own wording (ADR 0025, ADR 0079), so a test compares the headers and the functional part of the body.

## Edge cases to pin

- `CLAUDE_CODE_OAUTH_TOKEN` set and no Ryuzi variable: Ryuzi does not read it (ADR 0004).
- The Claude subscription warning of ADR 0014 shows for a token from the environment as it does for a saved sign-in.

## Scope

Owns: access/environment-sign-in.
Touches shared: the credential chain (`crates/ryuzi-engine/src/application/chat`, new sources).
Out of scope: the bearer token and `apiKeyHelper` (02) and the cloud platforms (10).

## Open questions

- The named configuration profiles (`ANTHROPIC_PROFILE`, `ANTHROPIC_CONFIG_DIR`) read credential files that another program of the vendor writes. `AGENTS.md` and ADR 0014 say Ryuzi never reads or imports tokens that other apps stored. AC3 and AC4 do not cover the profile form until this is answered.
