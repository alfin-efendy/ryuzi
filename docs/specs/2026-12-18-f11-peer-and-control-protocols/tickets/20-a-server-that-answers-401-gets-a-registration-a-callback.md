---
id: f11-peer-and-control-protocols/20
type: story
title: "A server that answers 401 gets a registration, a callback and a token"
status: ready-for-agent
blocked_by: []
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

A server that answers 401 gets a client registration, a browser callback on loopback and the token exchange, after the discovery Ryuzi already does. Demo path: run a print turn against a peer that needs a sign-in and watch it get a token.

## Why

Registration, the callback and the token exchange are not built, and nothing records the reference's `/token` request. Spec: f11-peer-and-control-protocols R22, with ADR 0050.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- The registration of a client, the loopback browser callback and the token exchange for a server that answers 401.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the registration request, the authorization request, the callback and the `/token` request of a server that answers 401 is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a peer with a protected-resource document, then the client registers, opens the authorization address, receives the callback on loopback and exchanges the code, as the fixture records with the substitutions of ADR 0037. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given a callback with a wrong state, an error or no answer, then the sign-in ends as recorded and no token is stored. Verify: a test at AS5.
- [ ] AC4 Given the existing discovery cases, then they still pass. Verify: `cargo test --test mcp_http` passes.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes. The browser is a script that follows the authorization address; the profile is a fresh one.

## Scope

Owns: mcp/oauth-flow.
Touches shared: none.
Out of scope: refresh and the protected store (the next ticket of R22) and `mcp login` (the ticket of R23).

## Open questions

None.
