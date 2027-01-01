---
id: f11-peer-and-control-protocols/21
type: story
title: "A server's sign-in is refreshed and kept in a protected store"
status: ready-for-agent
blocked_by: [20]
covers: [R22]
areas: [mcp/oauth-store]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: A server's sign-in is refreshed and kept in a protected store

## Outcome

The token of a signed-in server is refreshed before it expires or after a 401. The sign-in state of each server (its discovery state, registered client and token) is kept in the protected credential store under a scope of its own, and `mcp-needs-auth-cache.json` is written beside the store. Demo path: expire a stored token and call a peer tool.

## Why

Refresh and the protected store are not built, and Ryuzi writes neither `mcp-needs-auth-cache.json` nor any sign-in state (ADR 0037, the amendment on a tool server that answers 403). ADR 0050 part 3 decides what is kept and where, and its Consequences say the ticket that isolates peer authentication delivers it. The owner has agreed to that change of the store: tool server sign-in is in the first release with its state per server in the protected store (product-parity/D8), and Provider and credential work is ordinary work for agents (product-parity/D39). Spec: f11-peer-and-control-protocols R22, with ADR 0050.

Static reading of the reference, which the recording confirms or corrects (chunk-zm2xkyd6.js, chunk-bh762e2f.js):

- A refresh takes a lock file for the server. Under the lock it reads the store again and uses a token that another process has just refreshed.
- Clearing a sign-in revokes the refresh token and the access token at the authorization server's `revocation_endpoint`, when the metadata names one over http or https.
- A server in `mcp-needs-auth-cache.json` is not contacted for 900,000 ms (15 minutes).

## Interfaces

Consumes (exists at this ticket's base):
- The sign-in of one configured server that answered 401, its token and its `User-Agent: ryuzi/<version>` requests (from 20).
- The protected credential store and its protection by current-user DPAPI on Windows and the Keychain on macOS (ADR 0102), `crates/ryuzi-engine/src/adapters/output/credentials.rs` (existing). It holds secrets scoped to a Provider today.
Produces (what tickets 22, 24, 25, 27, 37, 57 and 58 build on):
- `per-server sign-in state in the protected store of ADR 0050`: `serverName`, `serverUrl`, `accessToken`, `discoveryState`, and after registration `clientId`, the issuer and the redirect URI, with the refresh token and the expiry, under a scope of its own for each server (ADR 0050, part 3).
- The secret saved by `--client-secret` is kept under the server's scope in that store.
- The refresh of a token before it expires or after a 401, and the removal of one server's state, which first revokes its tokens where the server allows it.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in a fresh profile whose `.credentials.json` the case seeds with an expired access token and a refresh token (the harness's own profile, never the user's). The cases are (a) a call with an expired token: the `/token` request with its refresh grant, and the retried call; (b) a refresh that the peer refuses, with the server's state in `system/init` and in `/mcp`; (c) a 401 on a call with a token that has not expired; (d) the profile's files after a completed sign-in, from the recording of ticket 20; (e) two sessions in one profile whose token has expired, with a peer that accepts each refresh token once; (f) a second start within 15 minutes of a 401, with the same entry and with an entry whose URL or headers were changed; (g) Clear authentication in `/mcp`, against a peer with a `revocation_endpoint` and against one without. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an expired token and a refresh token, then the client refreshes and retries the call once, and the refresh request equals recording (a) with the substitutions of ADR 0050. Given a 401 on a call, then it refreshes and retries once, as recorded in (c). Verify: a test at AS5 compares the fixtures.
- [ ] AC3 Given a refresh that fails, then the server is shown as needing sign-in, as recorded in (b). Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given two signed-in servers, then each has its own entry in the protected store, and the store never holds one server's entry under another's scope. Verify: a test at AS5 reads the store after the run, against an in-memory protector.
- [ ] AC5 Given any run of this ticket, then no file under the profile holds a token, a verifier or a client secret in the clear, and given a value that the protector cannot protect, then the sign-in reports the failure and saves nothing (ADR 0050, part 3; ADR 0002). Verify: a test at AS5 reads the profile after the run, with a protector that fails.
- [ ] AC6 Given a 401 with `resource_metadata`, then the server's discovery state is saved in the store, and `mcp-needs-auth-cache.json` is written beside the store with the content `mcp-http-auth-discovery-print.json` records (`{"peer":{"timestamp":<epoch ms>}}`) and no secret. Verify: a test at AS5 compares the fixture.
- [ ] AC7 Given two Sessions of one profile whose token for a server has expired, and a peer that accepts a refresh token once, then the peer gets one refresh request, both Sessions go on with the new token, and neither shows the server as needing sign-in. Verify: a test at AS5 with two processes counts the `/token` requests.
- [ ] AC8 Given a server in `mcp-needs-auth-cache.json` for less than 15 minutes, when a Session starts, then the server is not contacted and is shown as needing sign-in, as recorded in (f). Given an entry that the user has changed since, then it is contacted at once. Ryuzi does not copy the recorded delay where the recording shows one, because the reference removed it as a fault in 2.1.345. Verify: a test at AS5 reads the peer's log.
- [ ] AC9 Given the removal of one server's state, then its tokens are revoked as recorded in (g) and its entry leaves the store, also when the peer has no `revocation_endpoint` or refuses. Given a new sign-in to a server that is signed in already, then nothing is revoked. Verify: a test at AS5 reads the peer's log and the store.
- [ ] AC10 The ledger row of R22 in `ledger.md` names the new tests as proof, and its gap names only what tickets 55 and 56 build. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests it receives and the records Ryuzi writes, with the in-memory protector for the store (the root spec's port table: the protected store against an in-memory store). The peer is the one ticket 20 builds, which issues tokens.

## Edge cases to pin

- Two calls run at once over HTTP, and the server refuses the credentials of one: only the refused call is sent again after the refresh, and the other, which the server accepted, is never sent twice (2.1.353: "Fixed a case where an MCP tool call could run twice after an HTTP server rejected another request's credentials"). A test at AS5 counts the calls in the peer's log.

## Scope

Owns: mcp/oauth-store.
Touches shared: the protected credential store (a scope for a server instead of a Provider).
Out of scope: the command-line sign-in (the ticket of R23). What `/logout` and `auth logout` do to a tool server's sign-in: they log out one Provider (ADR 0035) and touch none.

## Open questions

None.
