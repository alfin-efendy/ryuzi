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

A subscription OAuth token given in the environment, or by a file descriptor where the system can read one, signs the run in, with the recorded wait after a 401, and workload identity federation authenticates requests, from its variables or from a named configuration profile of that type. A profile that holds the token of another program is not read. Demo path: set the variables, send a prompt to the recording endpoint and compare the requests with the fixtures.

## Why

Rows R11 and R12 are unmeasured: the ledger has no proof for them, and Ryuzi reads none of the variables. The harness reaches loopback only and records no sign-in, so each recording ends where the reference would call the vendor's token service. Two more facts belong here. `CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR` hands a key over as the token's descriptor does (`chunk-1hfkfs7w.js`, `zX`), and the fixture of AC1 records both (cases `fd0-token`, `fd0-key`). And since 2.1.352 some requests of a subscription with its own certificate settings go to paths below `/v1/messages/`, which the vendor announces for every paid subscription behind a proxy from January 2027 on (changelog 2.1.352), while Ryuzi posts all of them to `/v1/messages?beta=true`. Spec: f04-provider-access-and-models R10, R11, R12.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 04 builds on it):
- `RYUZI_OAUTH_TOKEN` signs a run in, with no saved account and no refresh token.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/access/oauth-variables-and-federation-print.json` holds the OAuth token variables, the 401 waits and the refresh lock variable, also with a TLS listener, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [x] AC2 The behaviour of the reference is recorded: `tests/fixtures/access/oauth-variables-and-federation-print.json` holds both descriptor variables, which the Windows build cannot read, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [x] AC3 The behaviour of the reference is recorded: `tests/fixtures/access/oauth-variables-and-federation-print.json` holds workload identity federation and the configuration profiles, with the exchange at a loopback token endpoint, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC4 Given the recordings, when Ryuzi runs with each recorded form, then the requests it sends before the vendor's token service equal the recordings in their paths and headers, the waits fall in the recorded ranges, and the exit status is the same. The product variables take Ryuzi's names (ADR 0004): `RYUZI_OAUTH_TOKEN`, `RYUZI_OAUTH_SCOPES`, `RYUZI_OAUTH_TOKEN_FILE_DESCRIPTOR`, `RYUZI_API_KEY_FILE_DESCRIPTOR`, `RYUZI_OAUTH_401_WAIT_MS` and `RYUZI_DISABLE_AUTH_REFRESH_LOCK`, and the `ANTHROPIC_*` variables keep theirs. No credential is shown, logged or written to the Session record. Verify: a test per form at the recording endpoint compares its fixture, with the Ryuzi names set in place of the recorded ones.
- [ ] AC5 Given a configuration profile of type `user_oauth`, which holds a token that another program stored, when `ANTHROPIC_PROFILE` and `ANTHROPIC_CONFIG_DIR` choose it, then Ryuzi does not read its token (`AGENTS.md`, ADR 0014), the run ends as a run with no credential ends, one stderr line names the profile and says why it is not used, and no request is sent. Verify: a test at the recording endpoint with a synthetic profile counts the requests and reads stderr.
- [ ] AC6 The ledger rows of R10, R11 and R12 name the new tests as proof. The gap of each says only what a live sign-in or a live federation exchange cannot prove, and the gap of R12 also names the `user_oauth` profile as a deliberate difference (ADR 0014). Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC7 The ledger gaps of R10 and R11 name the descriptor form, which no recording on Windows can prove. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint. A request's body holds prose that is Ryuzi's own wording (ADR 0025, ADR 0079), so a test compares the headers and the functional part of the body.

## Edge cases to pin

- `CLAUDE_CODE_OAUTH_TOKEN` set and no Ryuzi variable: Ryuzi does not read it (ADR 0004).
- The Claude subscription warning of ADR 0014 shows for a token from the environment as it does for a saved sign-in.
- A refresh lock that an ended process left behind, also one whose folder holds a file, does not block a refresh for good. The reference had this fault until 2.1.354 (its changelog: a leftover `.oauth_refresh.lock` folder with a file in it made every prompt fail with a 401), and Ryuzi does not copy it.
- The recording shows no path below `/v1/messages/`: with a certificate of its own and a base URL of its own, the reference posts to `/v1/messages?beta=true` (case `token-tls`). The first-party base URL cannot be recorded offline.
- The order of credentials: `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN` each win over the OAuth token. All three win over federation and over a profile (cases `token-and-key`, `fed-and-token`). `ANTHROPIC_PROFILE` wins over the four federation variables, and the four variables win over the profile named `default` (cases `profile-fed-and-quad`, `profile-fed-implicit-and-quad`).
- A print run reads no refresh token. With an access token it changes nothing, and alone the run is not logged in (cases `token-refresh-scopes`, `refresh-scopes-only`). The reference exchanges it in `auth login` only, which 04 builds.
- Scopes that hold `user:profile` make one request to the vendor's API host, which the proxy refused, and the run goes on (case `token-scopes-profile`).
- One 401 is retried and succeeds. A second 401 ends the run with status 1 (case `401-always`). `CLAUDE_CODE_OAUTH_401_WAIT_MS` adds its value to the pause of about 0.6 s before the retry (`retryGapsMs`). The shell shows `Please run /login · API Error: 401 …` (case `tty-token-401`).
- With a token from the environment no `.oauth_refresh.lock` is written, and the lock variable changes nothing (`lockNamesWritten`). The lock belongs to the renewal of a saved sign-in.
- On Windows both descriptor variables fail, because the reference opens `/proc/self/fd/N`. The run ends as a run with no credential (cases `fd0-token`, `fd0-key`). AC4 asks the same of Ryuzi on Windows.
- Federation sends a run to the token endpoint only with both the rule id and the organization id (cases `fed-no-org`, `fed-no-rule`). A missing or empty identity token file is tried again for about three minutes and then ends the run (cases `fed-missing-file`, `fed-empty-file`). A 400 from the token endpoint ends it at once, a 401 after one more try, a 500 after ten (cases `fed-token-400`, `fed-token-401`, `fed-token-500`).
- The access token is renewed before it ends. With 10 s left the next request waits for the new one. With 60 s left it takes the old one and the renewal runs beside it. A 401 renews it too (cases `fed-expiry-10`, `fed-short-expiry`, `fed-401-once`).
- A `user_oauth` profile that `ANTHROPIC_PROFILE` chooses wins over the four federation variables in the reference (case `profile-user-and-quad`). In Ryuzi that run ends as AC5 says, and it does not fall back to the variables.

## Scope

Owns: access/environment-sign-in.
Touches shared: the credential chain (`crates/ryuzi-engine/src/application/chat`, new sources).
Out of scope: the refresh token in the environment, which only `auth login` reads (04), the bearer token and `apiKeyHelper` (02), the cloud platforms (deferred, R17), and the live check of a saved account's renewal (27).

## Open questions

None.
