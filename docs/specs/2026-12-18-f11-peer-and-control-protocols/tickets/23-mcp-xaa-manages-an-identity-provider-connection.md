---
id: f11-peer-and-control-protocols/23
type: story
title: "mcp xaa manages an identity provider connection"
status: cancelled
blocked_by: [21]
covers: []
areas: [cli/mcp-xaa]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: mcp xaa manages an identity provider connection

## Outcome

Cancelled on 2027-01-01: R24 is withdrawn (D14 of `../spec.md`), because the reference removed XAA in 2.1.352. The number 23 stays with this file. The rest of this file is the text before the cancellation.

With `RYUZI_ENABLE_XAA` set, `mcp xaa setup`, `login`, `show` and `clear` manage an identity provider connection, and `mcp add --xaa` makes a server sign in through it. Without the variable, `mcp xaa` does not exist and `mcp add --xaa` is refused. Demo path: run `mcp xaa setup` and `mcp xaa show`.

## Why

Nothing records XAA, and Ryuzi does not have it. The reference registers `mcp xaa` only when `CLAUDE_CODE_ENABLE_XAA` is set (`chunk-4nc4k4gj.js`, `if(Wue())M(a,c)`). By ADR 0004 that variable is `RYUZI_ENABLE_XAA` in Ryuzi. A recording sets the reference's name, and a Ryuzi test sets Ryuzi's. Spec: f11-peer-and-control-protocols R24, decision D6.

## Interfaces

Consumes (exists at this ticket's base):
- `per-server sign-in state in the protected store of ADR 0050` (from 21): the store, and the sign-in code of 20 and 21 that reads a server's state from it.
- The `mcp` parser in `apps/cli/src/adapters/input/cli/mcp.rs`, where `xaa` is only a command word in `apps/cli/src/adapters/input/cli/hidden.rs` (existing).
- The user settings file reader and writer (existing).
- `tools/mcp-peer` with `--auth`, which serves discovery metadata but issues no token: `/authorize` answers 404 and `/token` answers 400 `invalid_grant` (`tools/mcp-peer/README.md`, existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for XAA is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. Each step is one print-mode run of the harness with `CLAUDE_CODE_ENABLE_XAA=1`, except the first group. The cases are: (a) the variable unset: `mcp xaa setup`, `mcp xaa show` and `mcp add --xaa` on an HTTP server; (b) `mcp xaa setup` with a valid issuer, with an issuer that is not a URL, with an `http://` issuer that is not loopback, with `--callback-port` 0, 70000 and `abc`, and with `--client-secret` once with and once without `MCP_XAA_IDP_CLIENT_SECRET` set; (c) `mcp xaa show` before and after `setup`; (d) `mcp xaa login` with no connection, with `--id-token <jwt>`, again with a cached token, with `--force`, and through the browser against an identity provider script on loopback that serves OIDC discovery, `/authorize` and `/token` (the harness's browser stub follows the authorization address); (e) `mcp xaa clear`; (f) `mcp add --xaa` without `--client-id`, without `--client-secret`, without a connection, on a stdio server, and a successful add on an HTTP server. The recording names which file of the profile holds the `xaaIdp` settings member, the IdP client secret and the cached id token. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `RYUZI_ENABLE_XAA` unset, then `mcp xaa` is refused, and `mcp add --xaa` ends with `--xaa needs RYUZI_ENABLE_XAA=1 in your environment` and exit status 1, as case (a) records with the variable's name substituted (ADR 0004). Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given the variable set, then the stdout, stderr, exit status and files of `setup`, `show`, `login` and `clear` equal cases (b) to (e), with `claude` in command hints replaced by `ryuzi` (ADR 0003) and `CLAUDE_CODE_ENABLE_XAA` by `RYUZI_ENABLE_XAA` (ADR 0004). The settings member is named `xaaIdp` and holds `issuer`, `clientId` and `callbackPort`, as the reference writes it to the user settings file. `MCP_XAA_IDP_CLIENT_SECRET` keeps its name, because it is an MCP-named variable (ADR 0004). Verify: a test at AS1 compares the fixtures. The browser login runs against the test's identity provider script.
- [ ] AC4 Given the IdP client secret and the cached id token, then they are kept in the protected store under a scope of their own for the issuer, and no file under the profile holds either in plaintext (ADR 0050, part 3, applied to the IdP's credentials). Verify: a test at AS1 reads every file of the profile after `setup --client-secret` and `login --id-token`, and finds neither value.
- [ ] AC5 Given `mcp add --xaa` with `--client-id` and `--client-secret` after `setup`, then the entry written equals case (f): its `oauth` member holds `clientId`, `callbackPort` when given, and `xaa` `true`. Given a peer that needs a sign-in, then the first connection signs in through the cached id token with the requests case (f) records, and the server's token is stored as ticket 21 stores it. Verify: a test at AS5 compares the fixture, with an authorization server and an identity provider added to `tools/mcp-peer` for this ticket, since the peer issues no token today.
- [ ] AC6 The ledger row of R24 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr, the exit status and the files left in the profile. AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes. The browser is a script that follows the authorization address.

## Scope

Owns: cli/mcp-xaa.
Touches shared: the `mcp` parser (`Command` and `parse` in `apps/cli/src/adapters/input/cli/mcp.rs`), and `tools/mcp-peer` (the endpoints XAA needs, added for this ticket only).
Out of scope: `mcp add` options other than `--xaa` (the ticket of R25), the sign-in of a server that does not use XAA (tickets 20 and 21), and `mcp login` (the ticket of R23).

## Open questions

None.
