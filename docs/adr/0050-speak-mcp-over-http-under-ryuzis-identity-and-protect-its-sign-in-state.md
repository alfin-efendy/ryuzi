# 0050. Speak MCP over HTTP under Ryuzi's identity, and keep MCP sign-in state in the protected store

- Status: accepted
- Date: 2026-12-12
- Decided by: under owner delegation, as an owner ruling
- Kind: deliberate difference, given per part below. It applies the rule of [ADR 0037](0037-keep-protocol-keys-and-substitute-product-values.md) and the environment names of [ADR 0004](0004-own-profile-and-environment-namespace.md) and [ADR 0046](0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md) to MCP over HTTP, and [ADR 0002](0002-user-bound-credentials.md)'s protected storage to MCP sign-in state.
- Deviates from reference: yes: the User-Agent value, the helper's variable names, where and how the sign-in state is kept, and the registered client name
- Spec: f08/R5; f11/R7; f11/R10; f11/R22; product-parity/D8
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D55 in the wave 9 report.

The wave 9 fixtures of the peer-protocol characterization under [`tests/fixtures/protocols/`](../../tests/fixtures/protocols/) leave these points `identity.undecided`:

- **User-Agent.** In print mode every MCP HTTP request carries `User-Agent: claude-code/2.1.337 (sdk-cli)` and `Accept-Encoding: identity` ([the Streamable HTTP client lifecycle](../../tests/fixtures/protocols/mcp-http-client-lifecycle-print.json), evidence `5c27eb2f-17cc-45da-8677-a2001f58c750`). Interactive start-up sends `(cli)` instead. Authenticate's discovery and registration requests go through the runtime's own HTTP client, with `User-Agent: Bun/1.4.6` and `Accept-Encoding: gzip, deflate, br, zstd` ([the /mcp panel and Authenticate](../../tests/fixtures/protocols/mcp-panel-authenticate-120x40.json), evidence `fb44532d-bc66-4d9a-8f97-7cee8be228a6`, re-measured as `8f7473d3-f544-42cc-9939-f6fcfcd5d373` and `4444c628-2314-47f8-8fa6-f3340cb473bf`).
- **The helper's environment.** A `headersHelper` runs with the comparator's environment plus `CLAUDE_CODE_MCP_SERVER_NAME` (the server's name), `CLAUDE_CODE_MCP_SERVER_URL`, `AI_AGENT`, `CLAUDE_CODE_ENTRYPOINT` (`sdk-cli`), `CLAUDE_CODE_MESSAGING_SOCKET` and `CLAUDE_CODE_MESSAGING_TOKEN`, among others; `CLAUDECODE` is not set ([headers, headersHelper and expansion](../../tests/fixtures/protocols/mcp-http-headers-and-helper-print.json), evidence `1d55e271-69d1-4d4c-aa6b-141addcd2390`).
- **Sign-in state.** After a 401 with `resource_metadata`, the comparator writes the discovery state to its profile's plaintext `.credentials.json`. The state goes under `mcpOAuth`, keyed `"{server}|{hex16}"`, with `serverName`, `serverUrl`, an empty `accessToken` and `discoveryState`. It also writes `mcp-needs-auth-cache.json`, and creates no Credential Manager target ([authentication discovery](../../tests/fixtures/protocols/mcp-http-auth-discovery-print.json), evidence `fb44532d-bc66-4d9a-8f97-7cee8be228a6`). After Authenticate registers a client, the entry adds `clientId`, the issuer and the redirect URI; the access token stays empty. Completing sign-in was not measured.
- **A proxy's 403.** A 403 from the HTTP proxy to an MCP request marks the server `needs-auth` without discovery, and a call then fails with a sign-in message ([proxy variables](../../tests/fixtures/protocols/mcp-http-proxy-print.json), evidence `1d55e271-69d1-4d4c-aa6b-141addcd2390`).
- **The registered client name.** Dynamic registration sends `"client_name":"Claude Code (peer)"`, with `peer` the configured server name, then the redirect URI, grant and response types, `token_endpoint_auth_method` `none` and `application_type` `native` (the panel fixture).

## Decision

1. **User-Agent: deliberate difference in value** ([ADR 0017](0017-live-proof-against-a-local-ollama-server.md), ADR 0037, [ADR 0042](0042-fetch-without-the-hosted-domain-check.md)). Every MCP HTTP or SSE request Ryuzi sends carries `User-Agent: ryuzi/<version>`, in print and interactive modes: transport, start-up, sign-in discovery, registration and token requests. The comparator's `claude-code/2.1.337 (sdk-cli)`, `(cli)` and `Bun/1.4.6` values have no counterpart. The other measured headers are parity. The `Accept-Encoding` list that the comparator's runtime sends on sign-in requests is not a contract: Ryuzi names only the encodings it decodes.
2. **The headers helper's variables: parity with identity substitution** (ADR 0004, ADR 0037, ADR 0046). A `headersHelper` gets `RYUZI_MCP_SERVER_NAME` and `RYUZI_MCP_SERVER_URL` with the comparator's values, and `RYUZI_ENTRYPOINT`. No `CLAUDE_CODE_*` name is set. A variable that serves a feature Ryuzi does not have is not set until a ticket delivers that feature: the messaging socket and token. `AI_AGENT` and `MCP_OAUTH_CALLBACK_PORT` are outside ADR 0004's prefixes and are not ruled here. They are listed as undecided, for one ruling that covers the hook, server and helper environments together. Contract: `mcp-http-headers-and-helper-print.json`.
3. **Sign-in state: parity for what is kept, deliberate difference for where and how** (ADR 0002; the [product design](../specs/2026-12-17-product-parity/spec.md#product-rules)'s "isolate peer credentials" and "never a plaintext fallback"). MCP sign-in state is a peer credential.
   - Ryuzi keeps what the comparator's `mcpOAuth` entry keeps for a server: `serverName`, `serverUrl`, `accessToken` and `discoveryState`, and after registration `clientId`, the issuer and the redirect URI.
   - It keeps them in its protected credential store, under a scope of its own for each server. No token, verifier or client secret is ever written in plaintext, and a value that cannot be protected is not saved.
   - The entry's key suffix is Ryuzi's own stable digest; the comparator's derivation is unmeasured and is not compared.
   - `mcp-needs-auth-cache.json`, which holds no secret, is written beside the store as measured.
   - Check: after the steps of `mcp-http-auth-discovery-print.json` and `mcp-panel-authenticate-120x40.json`, no file under the profile holds a token in plaintext.
   - The `/token` request and what is stored after a completed sign-in are unmeasured and stay unverified.
4. **A proxy's 403: parity.** A 403 from an HTTP proxy to an MCP request marks the server `needs-auth`, as `mcp-http-proxy-print.json` records, with the identity spans of its messages substituted ([ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md)). A server's own 403, a 403 to `CONNECT` and a 407 stay unverified until the peer-protocol characterization measures them.
5. **The registered client name: parity with identity substitution** (ADR 0037, ADR 0017). Dynamic registration sends `"client_name": "Ryuzi (<configured server name>)"`, and the rest of the body as `mcp-panel-authenticate-120x40.json` measures it.

Rationale: a User-Agent or client name that names the comparator would present Ryuzi as another client to a server (ADR 0017), while servers that read the measured shapes keep working with Ryuzi's values in them. Helper scripts written for the comparator read the server's name and URL, and the `RYUZI_` names keep them working after the rename that ADR 0004 already applies to hooks and servers. A sign-in token is a credential for a peer, and the design keeps peer credentials isolated and never in plaintext, so the comparator's plaintext file is not followed. For a proxy's 403 and the rest of the registration body, no accepted principle supports a difference.

**Amended 2027-01-01 — the value of `AI_AGENT` (the owner; spec f08-actions-and-tools R5).** Kind: parity with identity substitution (ADR 0003, ADR 0037). Ryuzi sets `AI_AGENT` where the comparator does, with its own name in the value: `ryuzi_<version>_harness`, with `-` for each `.` of the version, for every program that it starts, and `ryuzi_<version>_agent` for a command that the Model runs through Bash or PowerShell. As in the comparator, a value that another product set before Ryuzi started stays for the first kind, and the second kind always gets Ryuzi's. The name is outside ADR 0004's prefixes and names no product, so it keeps its name. Ryuzi reads it only to decide whether to replace it. This settles the `AI_AGENT` half of part 2 and of D59. `MCP_OAUTH_CALLBACK_PORT` stays undecided.

## Options not chosen

None recorded.

## Consequences

- Delivery: the credential store and the HTTP client are part of the provider work the owner does by hand (the provider handover). An entry that needs a change to either waits for that work or is agreed with the owner first.
- The ticket that configures and calls a peer as a client delivers parts 1, 2 and 4, and the ticket that isolates peer authentication delivers parts 3 and 5; each ticket carries an unchecked Delivery item. The peer-protocol characterization carries unchecked Measurement items for a server's own 403, a 403 to `CONNECT` and a 407, and for the `/token` request and the stored state after a completed sign-in.
- `AI_AGENT` and `MCP_OAUTH_CALLBACK_PORT` are open decision D59 in the delivery map. By static reading, `MCP_OAUTH_CALLBACK_PORT` is a variable the comparator reads to override its callback port, not one it sets for a child. The helper's other observed variables, which name no product (`COREPACK_ENABLE_AUTO_PIN`, `NoDefaultCurrentDirectoryInExePath` and `SHELL`), are not ruled here either.
- The register's F11 rows for the HTTP lifecycle, headers and `headersHelper`, authentication discovery, the `/mcp` panel and Authenticate, and the proxy variables point here.

## Evidence

None recorded for the decision. The amendment of 2027-01-01: the comparator's code `chunk-fjhhx5g5.js` (`xpl`, `RCs`) and `chunk-wq7wszhr.js` (`x5e`), the value `claude-code_2-1-337_harness` in `mcp-http-headers-and-helper-print.json`, and the owner's answer.
