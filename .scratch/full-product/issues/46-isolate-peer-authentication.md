# P32: Isolate peer authentication

ID: P32

Status: ready-for-agent

Milestone: M5

Families: F11

Seams: S1, S5

Requires gates: D0, M3, M4

Predecessors: P31

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P31: Configure and call a peer as a client](45-configure-and-call-a-peer-as-a-client.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Log in to one peer, cancel or expire a challenge, then disconnect. A second peer never receives its credential; distinguish an offline fixture from live authentication.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [ ] MCP sign-in under [ADR 0050](../../../docs/adr/0050-speak-mcp-over-http-under-ryuzis-identity-and-protect-its-sign-in-state.md) (D55).
  - What is kept: the comparator's `mcpOAuth` members for a server (`serverName`, `serverUrl`, `accessToken`, `discoveryState`, and after registration `clientId`, the issuer and the redirect URI).
  - Where: Ryuzi's protected credential store, under a scope of its own for each server, with Ryuzi's own stable digest as the key suffix. Nothing is kept in plaintext, and a value that cannot be protected is not saved. `mcp-needs-auth-cache.json` is written as measured.
  - Registration sends `"client_name": "Ryuzi (<configured server name>)"` and the rest of the measured body. Every sign-in request carries `User-Agent: ryuzi/<version>`.
  - Check: after the steps of `mcp-http-auth-discovery-print.json` and `mcp-panel-authenticate-120x40.json`, no file under the profile holds a token in plaintext.
  - The `/token` request and the stored state after a completed sign-in stay unverified until C11's queued item is recorded.
  - The credential store and the HTTP client are the owner's provider work ([handover](../provider-handover.md)); a change to either waits for that work or is agreed with the owner first.

Contract tracks: [C11](11-characterize-peer-and-control-protocols.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P31](45-configure-and-call-a-peer-as-a-client.md); authorized peer for live proof.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-12, owner rulings under delegation: [ADR 0050](../../../docs/adr/0050-speak-mcp-over-http-under-ryuzis-identity-and-protect-its-sign-in-state.md) (D55) settles where MCP sign-in state is kept and the registered client name. Parity for what is kept; a deliberate difference for where and how: Ryuzi's protected credential store, never plaintext. The Delivery item above states it.

- 2026-12-16, owner ruling: this slice is in the first release, built and tested against a mock server that asks for authentication unless the owner names a real one. State changed from ready-for-human to ready-for-agent; its contract tracks and prerequisites stand as written.
- 2026-12-16: the HTTP transport without authentication is built under ticket 45. This slice's own work, the per-server sign-in and its protected store, has not begun and still waits for the owner's agreement named in ADR 0050.

- 2026-12-16, owner ruling: agreed. The sign-in state of a tool server is kept for each server in the same protected store as the Provider accounts, as [ADR 0050](../../../docs/adr/0050-speak-mcp-over-http-under-ryuzis-identity-and-protect-its-sign-in-state.md) says; the work is built and tested against a mock server that asks for authentication. This slice no longer waits.

- 2026-12-16, first slice built: a tool server over HTTP that answers the first request with a `401` Bearer challenge is reported as needing a sign-in in print mode, as `fixtures/protocols/mcp-http-auth-discovery-print.json` records: three requests in all (the probe, the protected-resource metadata, the authorization-server metadata), no `initialize`, the init record lists the server with `"status":"needs-auth"`, none of its tools is offered, a call to one gets the recorded `tool_use_error`, the run ends as recorded. Deliberate limits of this slice: nothing is saved (no sign-in state, no cache file); the two metadata addresses are fetched only on the server's own scheme, host and port, without following a redirect and without any header the user configured for the server; a `401` that is not a Bearer challenge stays a failed server; the `403` and proxy cases are unchanged. The text added to the Provider request for such servers is Ryuzi's own wording (ADR 0025) and does not yet say where the sign-in is done. Still to build, in order: the mock server's completion mode; the protected per-server state (ADR 0050); `Authenticate` in the `/mcp` panel up to cancel; completion and reconnect. Not yet recorded and to be measured before the last two can be complete: the callback, the token request, the first request carrying a token, refresh, expiry, a refused token.

- 2026-12-17, a server's own 403 (`fixtures/protocols/mcp-http-server-403-print.json`, evidence `6a8d6835-c35a-425e-99b9-9f04d39b8fe9`; the [amendment of ADR 0037](../../../docs/adr/0037-keep-protocol-keys-and-substitute-product-values.md) of this date and ticket 45's note hold the whole of it). As far as this slice goes: a plain 403 on `initialize` lists the server as `needs-auth` with no discovery request, and a call to its tool connects again twice and then gets Ryuzi's sign-in text; a 403 with `WWW-Authenticate: Bearer error="insufficient_scope"` at start-up or on a call runs the four recorded metadata GETs on the same connection and stops there, without registering. Still not followed, and part of this slice: dynamic client registration (`POST /register`, whose body the recording gives) and its error as the server's or the call's failure; running a `headersHelper` again after a call's 403; `mcp-needs-auth-cache.json` and the discovery state, neither of which Ryuzi writes yet. Points to measure, shown by no recording: a retry that succeeds, configured static headers after a 403. Evidence: the `forbidden_*` tests in `tests/mcp_http.rs`.
