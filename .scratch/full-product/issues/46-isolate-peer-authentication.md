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
