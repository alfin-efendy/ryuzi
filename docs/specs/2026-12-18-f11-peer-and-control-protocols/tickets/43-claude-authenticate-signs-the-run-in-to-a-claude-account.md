---
id: f11-peer-and-control-protocols/43
type: story
title: "claude_authenticate signs the run in to a Claude account"
status: draft
blocked_by: [02]
covers: [R52]
areas: [control/authenticate]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: claude_authenticate signs the run in to a Claude account

## Outcome

The client signs the run in to a Claude account through `claude_authenticate` and its callback and completion requests, with Ryuzi's own sign-in (ADR 0014). Demo path: write `claude_authenticate`, open the `manualUrl` of the reply with a test double for the sign-in service, write `claude_oauth_callback` with the code and state, and read the account in the reply.

## Why

Nothing records `claude_authenticate` and its callback; Ryuzi's Claude sign-in is its own. Spec: f11-peer-and-control-protocols R52, with ADR 0014.

What the reference does, by static reading (`chunk-jweyq8hm.js`, the `claude_authenticate` branch; `chunk-9p64a4yc.js` for the request keys):
- `claude_authenticate` takes `loginWithClaudeAi` (default `true`) and `consoleProfile`. It starts the vendor's sign-in flow and answers at once with `manualUrl` and `automaticUrl`, and with `consoleProfile` when that is `true`.
- `claude_oauth_callback` takes `authorizationCode` and `state`. `claude_oauth_wait_for_completion` takes nothing. Both wait for the flow to end. Without a flow both answer with the error text `No active claude_authenticate flow`.
- At the end of the flow both answer with `account`, an object with `email`, `organization`, `subscriptionType`, `tokenSource`, `apiKeySource` and `apiProvider`. They add `storedLoginOrganizationUuid` only when the sign-in is pinned to an organization.

The probe harness cannot record the end of a flow. The reference's token exchange goes to the vendor's hosts. `CLAUDE_CODE_CUSTOM_OAUTH_URL` accepts only the vendor's approved hosts (`chunk-wraptv0c.js`), and no loopback address is one of them. The harness allows no sign-in and no contact with a host beyond loopback.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines and the single writer of `control_response` that carries the request's `request_id`; a handler is registered there for a subtype and never writes a reply itself (from 02).
- For each request a handler has in flight, a cancel signal that a `control_cancel_request` with the same `request_id` sets (from 02).
- Ryuzi's own Claude subscription sign-in with its authorization-code and PKCE grant, its manual and loopback callbacks, its protected credential store and its warning text (existing: `crates/ryuzi-engine/src/adapters/output/enrollment.rs`, `login`, `interactive_login`, `WARNING`; ADR 0014).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `claude_authenticate` with `loginWithClaudeAi` set and omitted, and for `claude_oauth_callback` and `claude_oauth_wait_for_completion` with no flow and for `claude_oauth_callback` with a `state` that no flow issued, is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, with a fresh profile and no sign-in. A case that would contact a host beyond loopback is not run: the fixture lists it as not recorded, with the reason. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `claude_authenticate` with `loginWithClaudeAi` omitted, then the reply is `success` and its `response` holds `manualUrl` and `automaticUrl` as the recording does, and no `consoleProfile` member. Both values are Ryuzi's own sign-in addresses of ADR 0014, and the values that vary between runs are normalized as the fixture says. Verify: a test at AS1 compares the keys and their order with the fixture and checks that each URL names Ryuzi's registered Claude sign-in endpoint.
- [ ] AC3 Given no flow, when the client writes `claude_oauth_callback` or `claude_oauth_wait_for_completion`, then the reply is `error` with the text `No active claude_authenticate flow` and the recorded `error_code`. Given a `claude_oauth_callback` whose `state` no flow issued, then the reply equals the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC4 Given a flow and a test double of the sign-in service on loopback, when the client writes `claude_oauth_callback` with the code and the `state` of the flow, or the double calls the loopback callback and the client writes `claude_oauth_wait_for_completion`, then the reply is `success` and its `response.account` holds `email`, `organization`, `subscriptionType`, `tokenSource`, `apiKeySource` and `apiProvider`, with values that describe Ryuzi's sign-in (ADR 0037). The harness cannot record this case, so the source of the reference decides the keys. Verify: a test at AS1.
- [ ] AC5 Given a flow whose exchange the double refuses, or a `control_cancel_request` for the waiting request, then the reply is `error` and the protected credential store holds nothing new. Verify: a test at AS1 that lists the store before and after.
- [ ] AC6 The ledger row of R52 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it. The sign-in service is a test double on loopback, as the tests of `enrollment.rs` use. No test uses a real account or a real sign-in.

## Scope

Owns: control/authenticate.
Touches shared: none.
Out of scope:
- The sign-in command and the Provider's credentials (F04).
- The login limits `forceLoginMethod`, `forceLoginOrgUUID` and `allowedProviders` on this request (f04-provider-access-and-models/09).
- A sign-in that the host owns (`oauth_token_refresh`, `host_auth_token_refresh`: R53, ADR 0076).

## Hints (may be stale)

- The reference's `claude_authenticate` branch also runs a Console profile check, an organization pin and a hybrid sign-in. They are vendor features of the reference's account system.

## Open questions

This ticket waits for these answers, which change what it builds.

1. What does Ryuzi answer to `loginWithClaudeAi: false` and to `consoleProfile: true`? In the reference they start a Console sign-in that creates a Console profile, and Ryuzi has no such sign-in. ADR 0014 does not say.
2. Where does the warning of ADR 0014 appear on this path? The warning is due "at login". The reply has no member for it, and ADR 0037 keeps the reply's keys.
