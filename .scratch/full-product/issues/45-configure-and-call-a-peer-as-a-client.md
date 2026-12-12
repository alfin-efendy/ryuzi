# P31: Configure and call a peer as a client

ID: P31

Status: ready-for-agent

Milestone: M5

Families: F09, F11

Seams: S1, S4, S5

Requires gates: D0, M3, M4

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Add/list/select an MCP peer, negotiate a capability, cancel its request and remove it. Unknown capabilities and a disconnect produce no success or widened grant.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [ ] MCP over HTTP under [ADR 0050](../../../docs/adr/0050-speak-mcp-over-http-under-ryuzis-identity-and-protect-its-sign-in-state.md) (D55).
  - Every MCP HTTP or SSE request carries `User-Agent: ryuzi/<version>`, and the other measured headers stay as measured; `Accept-Encoding` names only the encodings Ryuzi decodes.
  - A `headersHelper` gets `RYUZI_MCP_SERVER_NAME`, `RYUZI_MCP_SERVER_URL` and `RYUZI_ENTRYPOINT`, and no `CLAUDE_CODE_*` name.
  - A proxy's 403 marks the server needs-auth.
  - A server's own 403, a 403 to `CONNECT` and a 407 stay unverified until C11's queued items are recorded.
  - The HTTP client is the owner's provider work ([handover](../provider-handover.md)); a change to it waits for that work or is agreed with the owner first.
- [ ] In print mode, do not start an untrusted Workspace's `.mcp.json` servers ([ADR 0052](../../../docs/adr/0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md), D54). No server command of that file is started, and one stderr notice in the ADR's form names the trust remedy. Machine-readable output reports the server as the comparator reports one that `disabledMcpjsonServers` keeps from starting. Servers that the user configured outside the Workspace's files, and servers named on the command line, start. A test proves that no such command starts.

Contract tracks: [C09](09-characterize-settings-and-policy.md), [C11](11-characterize-peer-and-control-protocols.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3, M4; controlled peer.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: the owner edit of [ADR 0037](../../../docs/adr/0037-keep-protocol-keys-and-substitute-product-values.md) fixes the MCP client's `_meta` key (`ryuzi/toolUseId`), the `server/discover` probe and `.mcp.json` (parity), and the user and local scopes (Ryuzi's profile state). [ADR 0046](../../../docs/adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md) (D44) gives the servers Ryuzi starts `RYUZI=1` and `RYUZI_ENTRYPOINT`.
- 2026-12-12, owner rulings under delegation:
  - [ADR 0050](../../../docs/adr/0050-speak-mcp-over-http-under-ryuzis-identity-and-protect-its-sign-in-state.md) (D55) fixes MCP over HTTP's User-Agent (`ryuzi/<version>`), the `headersHelper`'s `RYUZI_` variables and a proxy's 403 (needs-auth), now a Delivery item above. `AI_AGENT` and `MCP_OAUTH_CALLBACK_PORT` are open decision D59.
  - D54 stays open with the owner. ADR 0037 rules the `.mcp.json` half: in print mode a project server starts in an untrusted Workspace as in a trusted one. The owner has been asked whether that bullet stands together with the hooks half. Until the owner answers, nothing delivers an untrusted Workspace's `.mcp.json` servers in print mode. An MCP client delivered before then starts them only where the Workspace is trusted, and its clearance lists the untrusted print case as not delivered, pending D54.
- 2026-12-12, owner ruling given by the owner in person: D54 is settled by [ADR 0052](../../../docs/adr/0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md), a deliberate difference that reverses ADR 0037's bullet on project servers for an untrusted Workspace. The comment above that calls D54 open is superseded, and the last Delivery item states what to deliver.
