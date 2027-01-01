---
id: f04-provider-access-and-models/05
type: story
title: "Subscription OAuth variables and workload identity federation sign a run in"
status: ready-for-agent
blocked_by: []
covers: [R10, R11, R12]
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

A subscription OAuth token, refresh token and scopes given in the environment or by a file descriptor sign the run in, with the recorded wait after a 401 and the refresh lock, and workload identity federation authenticates requests, from its variables or from a named configuration profile of that type. A profile that holds the token of another program is not read. Demo path: set the variables, send a prompt to the recording endpoint and compare the requests with the fixtures.

## Why

Rows R11 and R12 are unmeasured: nothing records them, and Ryuzi reads none of the variables. The harness reaches loopback only and records no sign-in, so each recording ends where the reference would call the vendor's token service. Two more facts belong here. `CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR` hands a key over as the token's descriptor does (`chunk-1hfkfs7w.js`, `zX`), and no fixture holds it. And since 2.1.352 some requests of a subscription with its own certificate settings go to paths below `/v1/messages/`, which the vendor announces for every paid subscription behind a proxy from January 2027 on (changelog 2.1.352), while Ryuzi posts all of them to `/v1/messages?beta=true`. Spec: f04-provider-access-and-models R10, R11, R12.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 04 builds on it):
- `RYUZI_OAUTH_TOKEN` signs a run in, with no saved account and no refresh token.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `CLAUDE_CODE_OAUTH_TOKEN` alone, with `CLAUDE_CODE_OAUTH_REFRESH_TOKEN` and `CLAUDE_CODE_OAUTH_SCOPES`, for a 401 answer with `CLAUDE_CODE_OAUTH_401_WAIT_MS` set to a short value, and with `CLAUDE_CODE_DISABLE_AUTH_REFRESH_LOCK`, is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. `CLAUDE_CODE_OAUTH_TOKEN` alone is recorded a second time with `NODE_EXTRA_CA_CERTS` set and a loopback TLS listener. The fixture records the path and the headers of each request, the wait as a range, the lock file the reference writes and the point where it would reach the vendor's token service. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 The reference's behaviour for `CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR` and `CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR` is recorded in the same way when the harness can hand an open descriptor to the process. When it cannot, the fixture says so, and the ledger gaps of R10 and R11 name the descriptor form. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 The reference's behaviour for workload identity federation (`ANTHROPIC_FEDERATION_RULE_ID`, `ANTHROPIC_ORGANIZATION_ID`, `ANTHROPIC_WORKSPACE_ID` and `ANTHROPIC_IDENTITY_TOKEN_FILE`), and for a configuration profile of type `oidc_federation` that the case writes and that `ANTHROPIC_PROFILE` and `ANTHROPIC_CONFIG_DIR` choose, is recorded in the same way, up to the point where it would call the vendor's token service. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given the recordings, when Ryuzi runs with each recorded form, then the requests it sends before the vendor's token service equal the recordings in their paths and headers, the waits fall in the recorded ranges, and the exit status is the same. The product variables take Ryuzi's names (ADR 0004): `RYUZI_OAUTH_TOKEN`, `RYUZI_OAUTH_REFRESH_TOKEN`, `RYUZI_OAUTH_SCOPES`, `RYUZI_OAUTH_TOKEN_FILE_DESCRIPTOR`, `RYUZI_API_KEY_FILE_DESCRIPTOR`, `RYUZI_OAUTH_401_WAIT_MS` and `RYUZI_DISABLE_AUTH_REFRESH_LOCK`, and the `ANTHROPIC_*` variables keep theirs. No credential is shown, logged or written to the Session record. Verify: a test per form at the recording endpoint compares its fixture, with the Ryuzi names set in place of the recorded ones.
- [ ] AC5 Given a configuration profile of type `user_oauth`, which holds a token that another program stored, when `ANTHROPIC_PROFILE` and `ANTHROPIC_CONFIG_DIR` choose it, then Ryuzi does not read its token (`AGENTS.md`, ADR 0014), the run ends as a run with no credential ends, one stderr line names the profile and says why it is not used, and no request is sent. Verify: a test at the recording endpoint with a synthetic profile counts the requests and reads stderr.
- [ ] AC6 The ledger rows of R10, R11 and R12 name the new tests as proof. The gap of each says only what a live sign-in or a live federation exchange cannot prove, and the gap of R12 also names the `user_oauth` profile as a deliberate difference (ADR 0014). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint. A request's body holds prose that is Ryuzi's own wording (ADR 0025, ADR 0079), so a test compares the headers and the functional part of the body.

## Edge cases to pin

- `CLAUDE_CODE_OAUTH_TOKEN` set and no Ryuzi variable: Ryuzi does not read it (ADR 0004).
- The Claude subscription warning of ADR 0014 shows for a token from the environment as it does for a saved sign-in.
- A refresh lock that an ended process left behind, also one whose folder holds a file, does not block a refresh for good. The reference had this fault until 2.1.354 (its changelog: a leftover `.oauth_refresh.lock` folder with a file in it made every prompt fail with a 401), and Ryuzi does not copy it.
- When the recording shows a path below `/v1/messages/`, the saved subscription accounts (R47) use the same path as the token from the environment, because both take the same request lane.

## Scope

Owns: access/environment-sign-in.
Touches shared: the credential chain (`crates/ryuzi-engine/src/application/chat`, new sources).
Out of scope: the bearer token and `apiKeyHelper` (02), the cloud platforms (deferred, R17), and the live check of a saved account's renewal (27).

## Open questions

None.
