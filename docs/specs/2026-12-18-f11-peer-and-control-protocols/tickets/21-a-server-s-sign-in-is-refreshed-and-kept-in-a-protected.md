---
id: f11-peer-and-control-protocols/21
type: story
title: "A server's sign-in is refreshed and kept in a protected store"
status: draft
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

Refresh and the protected store are not built, and Ryuzi writes neither `mcp-needs-auth-cache.json` nor any sign-in state (ADR 0037, the amendment on a tool server that answers 403). ADR 0050 part 3 decides what is kept and where, and its Consequences say the ticket that isolates peer authentication delivers it. Spec: f11-peer-and-control-protocols R22, with ADR 0050.

## Interfaces

Consumes (exists at this ticket's base):
- The sign-in of one configured server that answered 401, its token and its `User-Agent: ryuzi/<version>` requests (from 20).
- The protected credential store and its protection by current-user DPAPI, `crates/ryuzi-engine/src/adapters/output/credentials.rs` (existing). It holds secrets scoped to a Provider today.
Produces (what tickets 22 and 23 build on):
- `per-server sign-in state in the protected store of ADR 0050`: `serverName`, `serverUrl`, `accessToken`, `discoveryState`, and after registration `clientId`, the issuer and the redirect URI, with the refresh token and the expiry, under a scope of its own for each server (ADR 0050, part 3).
- The secret saved by `--client-secret` is kept under the server's scope in that store.
- The refresh of a token before it expires or after a 401, and the removal of one server's state.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as fixtures beside the existing ones, by the measuring rules of `AGENTS.md`, in a fresh profile whose `.credentials.json` the case seeds with an expired access token and a refresh token (the harness's own profile, never the user's). The cases are (a) a call with an expired token: the `/token` request with its refresh grant, and the retried call; (b) a refresh that the peer refuses, with the server's state in `system/init` and in `/mcp`; (c) a 401 on a call with a token that has not expired; (d) the profile's files after a completed sign-in, from the recording of ticket 20. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an expired token and a refresh token, then the client refreshes and retries the call once, and the refresh request equals recording (a) with the substitutions of ADR 0050. Given a 401 on a call, then it refreshes and retries once, as recorded in (c). Verify: a test at AS5 compares the fixtures.
- [ ] AC3 Given a refresh that fails, then the server is shown as needing sign-in, as recorded in (b). Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given two signed-in servers, then each has its own entry in the protected store, and the store never holds one server's entry under another's scope. Verify: a test at AS5 reads the store after the run, against an in-memory protector.
- [ ] AC5 Given any run of this ticket, then no file under the profile holds a token, a verifier or a client secret in the clear, and given a value that the protector cannot protect, then the sign-in reports the failure and saves nothing (ADR 0050, part 3; ADR 0002). Verify: a test at AS5 reads the profile after the run, with a protector that fails.
- [ ] AC6 Given a 401 with `resource_metadata`, then the server's discovery state is saved in the store, and `mcp-needs-auth-cache.json` is written beside the store with the content `mcp-http-auth-discovery-print.json` records (`{"peer":{"timestamp":<epoch ms>}}`) and no secret. Verify: a test at AS5 compares the fixture.
- [ ] AC7 The ledger row of R22 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests it receives and the records Ryuzi writes, with the in-memory protector for the store (the root spec's port table: the protected store against an in-memory store). The peer is the one ticket 20 builds, which issues tokens.

## Scope

Owns: mcp/oauth-store.
Touches shared: the protected credential store (a scope for a server instead of a Provider).
Out of scope: the command-line sign-in (the ticket of R23).

## Open questions

- Does the owner agree to the change of the protected credential store that a per-server scope needs? ADR 0050 (Consequences) says an entry that needs a change to the credential store waits for the owner's provider work or is agreed with the owner first. The ticket waits for the answer, and then becomes `ready-for-agent`.
