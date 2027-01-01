---
id: f11-peer-and-control-protocols/55
type: story
title: "A sign-in copes with the addresses, scopes and pages that real servers answer with"
status: ready-for-agent
blocked_by: [20]
covers: [R22]
areas: [mcp/oauth-servers]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 55: A sign-in copes with the addresses, scopes and pages that real servers answer with

## Outcome

A sign-in asks for the scope that the server names, picks its local port as the reference does, and says in one sentence what to check when a server answers with a web page. Demo path: sign in to a peer whose registration answers with an HTML error page and read the one line that Ryuzi prints.

## Why

Ticket 20 builds the sign-in for a server that answers by the book. The reference's changelog and code name what real servers do:

- 2.1.349: "Fixed MCP sign-in not asking for the scope that the server names, which could give a token that the server then refused".
- 2.1.354: "Fixed `/mcp` and `claude mcp list`, `get` and `login` showing raw HTML when an MCP server answers client registration with an error page; they now say what to check". The strings of 2.1.358 hold the sentence `Sign-in returned a web page. Check your proxy, and the URL and any API key in this server's config.`
- 2.1.341: "Changed how MCP sign-in picks its local port: if your provider accepts only one port, set it with `--callback-port`". The rule itself stands in no text, so it is measured.
- `MCP_OAUTH_CLIENT_METADATA_URL` names a client by a metadata document in place of a registration, the callback gives up after 300,000 ms, and a port in use has its own message (chunk-zm2xkyd6.js).

Spec: f11-peer-and-control-protocols R22, with ADR 0050.

## Interfaces

Consumes (exists at this ticket's base):
- The sign-in of one configured server that answered 401, with its registration, callback on loopback and token exchange, and the peer that issues a token (from 20).
Produces (what 58 and 59 show):
- `the one-line reason of a failed sign-in, which never holds the server's page`

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-oauth-servers-print.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with a script as the browser and peers on loopback, as ticket 20 records. The cases are (a) a 401 whose challenge names a `scope`, one that names none beside metadata with `scopes_supported`, and each with `oauth.scopes` in the entry: the scope of the authorization request; (b) a registration, and a token request, answered with an HTML page and status 200, 403 and 502; (c) the callback port with no setting, at the second sign-in of the same server, and when that port is taken; (d) `oauth.callbackPort` with the port held by another program; (e) `MCP_OAUTH_CLIENT_METADATA_URL` set, with a server whose metadata accepts such a client and one whose does not. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a challenge that names a scope, then the authorization request asks for the scope that (a) records. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given a registration or a token request answered with a web page, then the sign-in fails with the recorded sentence, and no part of the page stands in stdout, stderr, the screen or `system/init`. Verify: a test at AS5 compares the fixture and looks for a marker of the page.
- [ ] AC4 Given no port setting, then the callback listens on the port that (c) records, and the redirect address of the registration and of the authorization request name the same port. Verify: a test at AS5 compares the fixture.
- [ ] AC5 Given a fixed port that another program holds, then the sign-in fails with `OAuth callback port <port> is already in use` and the recorded hint for finding that program, and nothing is stored. Verify: a test at AS5 compares the fixture.
- [ ] AC6 Given the metadata document of (e), then the client is named by it as recorded, and a server that does not accept it gets a registration. Verify: a test at AS5 compares the fixture.
- [ ] AC7 Given nobody who finishes the sign-in, then it ends after 300,000 ms with `Authentication timeout` and the port is free again. The harness does not wait that long, so the source of 2.1.337 decides. Verify: a unit test with a shortened limit.
- [ ] AC8 The ledger row of R22 in `ledger.md` names the new tests as proof, and its gap loses these points. When nothing is left of the gap, the state is `delivered`. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests it receives, with a script as the browser and a fresh profile.

## Scope

Owns: mcp/oauth-servers.
Touches shared: the test peer of ticket 20 (more answers).
Out of scope: the stored sign-in, its refresh and its revocation (21), the panel (58), and the two commands that print a server's state (59).

## Open questions

None.
