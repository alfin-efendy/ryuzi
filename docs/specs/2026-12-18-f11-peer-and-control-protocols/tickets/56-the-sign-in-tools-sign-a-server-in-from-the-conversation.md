---
id: f11-peer-and-control-protocols/56
type: story
title: "The sign-in tools sign a server in from the conversation"
status: ready-for-agent
blocked_by: [20]
covers: [R22]
areas: [mcp/oauth-tools]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 56: The sign-in tools sign a server in from the conversation

## Outcome

The Model starts the sign-in of a tool server with `mcp__<server>__authenticate` and hands the address to the user, and the server's tools are there once the user finished in the browser. Demo path: in the shell, with a peer that needs a sign-in and a script as the browser, let the Model call `mcp__peer__authenticate` and then one of the peer's tools.

## Why

The shell offers `mcp__<server>__authenticate` and `mcp__<server>__complete_authentication` for a server that answered 401, and both fail at once with "sign-in is not yet available" (`shell_sign_in_tools_fail_plainly_before_the_sign_in_exists` in `crates/ryuzi-engine/src/application/tools.rs`). engine-session-and-turn/48 is done with that criterion left to the sign-in of ticket 20, and no ticket of this set named the two tools. The changelog of 2.1.354 says how they end: "Changed MCP sign-ins that Claude starts to finish from your browser again, without the second question in Claude Code that 2.1.353 added". Spec: f11-peer-and-control-protocols R22 and engine-session-and-turn R20.

Static reading of 2.1.337, which the recording confirms or corrects (chunk-bdv9drsv.js): `authenticate` answers with the authorization address and goes on waiting for the callback. `complete_authentication` takes `callback_url`, for a browser that cannot reach the loopback address. It asks the user first, with a warning that an address from anywhere else can connect the server to someone else's account.

## Interfaces

Consumes (exists at this ticket's base):
- The sign-in of one configured server that answered 401, which reports the authorization address to its caller before it waits for the callback, and its cancellation (from 20).
- The two tools as deferred tools of the shell, with the input schemas of `tests/fixtures/protocols/mcp-http-auth-discovery-120x40.json` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-sign-in-tools-120x40.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in the terminal of the harness with the peer of ticket 20 and a script as the browser. The cases are (a) `authenticate`, the browser that finishes, and the request after it; (b) a second `authenticate` while the first waits; (c) `complete_authentication` with the right address, with the `state` of another sign-in, with an address without a code, and with no sign-in in progress; (d) the question before `complete_authentication`, answered with yes and with no, with and without an allow rule for the server. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `authenticate`, then the sign-in starts, the result carries the authorization address and what the user has to do, and the Turn goes on. The prose is Ryuzi's own and is compared by its facts (ADR 0025, ADR 0079). Verify: a test at AS2 compares the fixture.
- [ ] AC3 Given the user finished in the browser, then the server is connected without another question, and the next request announces its tools as recorded. Verify: a test at AS2 compares the fixture and reads the requests.
- [ ] AC4 Given `complete_authentication`, then the user is asked as (d) records, also when a rule allows the server's tools, and a no stores nothing. Given a yes and the right address, then the sign-in completes. Verify: a test at AS2 compares the fixture.
- [ ] AC5 Given each wrong call of (b) and (c), then the result is the recorded error, and a sign-in in progress goes on waiting. Verify: a test at AS2 compares the fixture.
- [ ] AC6 Given any case, then no token, code or verifier stands in a tool result, in the journal or on the screen. Verify: a test reads the journal and the requests for the values that the peer issued.
- [ ] AC7 `shell_sign_in_tools_fail_plainly_before_the_sign_in_exists` is replaced by AC2 to AC5, and the ledger row of R22 in `ledger.md` names the new tests as proof and loses the two tools from its gap. When nothing is left of the gap, the state is `delivered`. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell on conhost with the mock Provider, whose scripted replies call the tools, and the peer of ticket 20 (AS5).

## Scope

Owns: mcp/oauth-tools.
Touches shared: none.
Out of scope: print mode, which offers neither tool; the question that the shell itself asks when a call needs a sign-in (57); and the stored sign-in (21).

## Open questions

None.
