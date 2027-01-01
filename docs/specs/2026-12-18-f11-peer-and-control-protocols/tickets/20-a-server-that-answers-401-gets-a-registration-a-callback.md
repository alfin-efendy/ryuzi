---
id: f11-peer-and-control-protocols/20
type: story
title: "A server that answers 401 gets a registration, a callback and a token"
status: ready-for-agent
blocked_by: [03]
covers: [R22]
areas: [mcp/oauth-flow]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: A server that answers 401 gets a registration, a callback and a token

## Outcome

The sign-in of a remote server that answered 401 is built past the discovery Ryuzi already does: client registration, the authorization request, a callback on a loopback address and the token exchange. The token is kept in memory for the run, and the next request to the server carries it. Demo path: run the new sign-in test against a peer that needs a sign-in, with a script as the browser, and read the peer's log: registration, `/authorize`, the callback, `/token`, and the first request with a Bearer token.

## Why

Registration, the authorization request, the callback and the token exchange are not built. The recorded Authenticate screen (`tests/fixtures/protocols/mcp-panel-authenticate-120x40.json`) stops at "Waiting for you to sign in", and no recording shows a completed sign-in or the `/token` request (ADR 0050, part 3). The entry's `oauth` members (`clientId`, `callbackPort`, `authServerMetadataUrl`, `scopes`) are read by ticket 03 and are acted on here. Spec: f11-peer-and-control-protocols R22, with ADR 0050.

## Interfaces

Consumes (exists at this ticket's base):
- The entry's `oauth` members `clientId`, `callbackPort`, `authServerMetadataUrl` and `scopes`, parsed and kept (from 03).
- The sign-in discovery for a 401 with `resource_metadata` (`sign_in_discovery` and `discovery_stops_at_foreign_origins_and_invalid_metadata` in `apps/cli/tests/mcp_http.rs`) and `User-Agent: ryuzi/<version>` on every MCP HTTP request (ADR 0050, part 1) (existing).
Produces (what tickets 19, 21, 22, 55 and 56 build on):
- The sign-in of one configured server that answered 401. It registers a client with `client_name` `Ryuzi (<server name>)` (ADR 0050, part 5), reports the authorization address to its caller before it waits for the callback, takes the callback on a loopback address, exchanges the code at the token endpoint, and returns the token or the failure. Its caller can cancel it. Its discovery, registration and token requests carry `User-Agent: ryuzi/<version>`.
- The opener of an authorization address: it starts the command named by `BROWSER` with the address, as `mcp-panel-authenticate-120x40.json` records. With `BROWSER` unset it follows the reference's source, which no recording can show because the harness forbids a visible window.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in a fresh profile, with a script as the `BROWSER` command that follows the authorization address, and a peer that issues a token (the harness's own peer, on loopback). The cases are (a) a sign-in that completes, for a server whose address has a path and for one whose address has none: the registration request, the authorization request (its query keys), the callback, the `/token` request, and the first MCP request after it; (b) a callback with a wrong `state`, a callback with an `error` parameter, and a sign-in that the user cancels (Esc in the shell, as `mcp-panel-authenticate-120x40.json` records); (c) the entry's `oauth.clientId` with `MCP_CLIENT_SECRET` set, `oauth.callbackPort` and `MCP_OAUTH_CALLBACK_PORT`, `oauth.authServerMetadataUrl` and `oauth.scopes`, each in a case of its own. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a peer with a protected-resource document, then the sign-in registers, hands out the authorization address, receives the callback on loopback and exchanges the code, and the requests equal fixture (a) with the substitutions of ADR 0037 and ADR 0050 (the `User-Agent` and the `client_name`). Their `resource` is the address as the entry has it: an address without a path gets no slash, because 2.1.354 mended "sign-in failing for some MCP servers that use Microsoft Entra ID, because Claude Code added a slash to the server's address". Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given a callback with a wrong `state`, a callback with an `error` parameter, or a cancel, then the sign-in ends with the failure of recording (b), no token is kept, and the next request to the server carries no Bearer token. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given the exchange succeeded, then the server's next request carries `Authorization: Bearer <access token>` as recording (a) shows, and the token appears in no file under the profile. Verify: a test at AS5 compares the fixture and reads the profile after the run.
- [ ] AC5 Given each case of (c), then the request that carries the setting equals its recording: the pre-registered client with no registration request, the callback address with the chosen port, the metadata address, and the scopes. `MCP_CLIENT_SECRET` and `MCP_OAUTH_CALLBACK_PORT` are read under these names (the spec's notes on the rows, ADR 0004). Verify: a test at AS5 compares the fixtures.
- [ ] AC6 Given `BROWSER` set, then the opener starts that command once with the authorization address, as recording (a) shows, and given `BROWSER` unset, then the command line it would start is the one the reference's source builds on this platform. Verify: a test at AS5 compares the fixture, and a unit test checks the command line without starting it.
- [ ] AC7 Given the discovery cases that exist today, then they still pass. Verify: `cargo test --test mcp_http` passes.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests it receives and the records Ryuzi writes. The browser is a script that follows the authorization address; the profile is a fresh one. `tools/mcp-peer --auth` serves discovery and registration, but its `/authorize` answers 404 and its `/token` answers 400, so this ticket gives the test peer a `/authorize` that redirects to the callback and a `/token` that issues a token (a test-local peer, or a new option of `tools/mcp-peer`, which then documents it in its README). The sign-in runs without a screen: the test calls the sign-in directly, and tickets 19, 22, 56 and 57 give it its callers.

## Scope

Owns: mcp/oauth-flow.
Touches shared: `tools/mcp-peer` if the test peer is built there. The shared HTTP client of `crates/ryuzi-engine/src/adapters/output/http.rs` may be changed where the sign-in needs it. The owner agreed to such work (product-parity/D8 and D39), so the limit that ADR 0050 sets in its Consequences is met. The pull request names the change, and the Providers' requests stay as they are.
Out of scope: refresh and the protected store (ticket 21), `mcp login` (22), and what ticket 55 builds: the scope that a server names, a web page in place of an answer, the choice of the callback port, a client named by a metadata document (`MCP_OAUTH_CLIENT_METADATA_URL`) and the callback timeout.

## Hints (may be stale)

- Registration, issuer checks and the metadata-document default are in `chunk-zm2xkyd6.js` of the reference.

## Open questions

None.
