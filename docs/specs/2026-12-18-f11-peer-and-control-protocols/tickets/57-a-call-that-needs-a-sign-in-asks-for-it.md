---
id: f11-peer-and-control-protocols/57
type: story
title: "A call that needs a sign-in asks whether to sign in now"
status: ready-for-agent
blocked_by: [21]
covers: [R60]
areas: [mcp/oauth-question]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 57: A call that needs a sign-in asks whether to sign in now

## Outcome

When a tool server refuses a call because nobody is signed in, or because the sign-in lacks a scope, the shell asks whether to sign in now, opens the browser on a yes and makes the call once more. Demo path: in the shell, let the Model call a tool of a peer that answers the call with 401, choose to sign in with a script as the browser, and read the tool's result.

## Why

- 2.1.349: "Added a sign-in prompt when an MCP server or a claude.ai connector asks for authentication during a tool call". The strings of 2.1.358 hold the question `MCP server "<name>" needs you to sign in to use this tool. Sign in now?` and the refusal `The tool call fails. You can sign in later with /mcp`.
- 2.1.337 already asked when a server wants a further scope (chunk-bh762e2f.js): `MCP server "<name>" needs additional permissions for this tool (it asked for the scope "<scope>"). Re-authenticate now?`, with the choices `Re-authenticate in browser` and `Not now`. The call is made once more after the sign-in, and a server that asks for the same scope again is not asked about again in that Session.

In Ryuzi both calls fail, with the text of the server or with `Insufficient scope: required <scope>` (ADR 0037, the amendment on a tool server that answers 403). Over the legacy SSE transport a 401 to a call starts no sign-in either (`sse-refused-401` in `tests/fixtures/background/mcp-move-trouble-print.json`). Spec: f11-peer-and-control-protocols R60.

## Interfaces

Consumes (exists at this ticket's base):
- The stored sign-in of a server, its refresh after a 401, and the sign-in itself with its opener of an authorization address (from 21, which builds on 20).
- The question of the shell with choices, as a permission prompt or AskUserQuestion draws it (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-sign-in-question-120x40.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in the terminal of the harness with the peer of ticket 20 and a script as the browser. The cases are (a) a call answered 401 with no stored sign-in, and with one whose refresh the server refuses; (b) a call answered 403 with `insufficient_scope` and a scope; each of them answered with every choice and with Esc; (c) a server that refuses again after the new sign-in; (d) two calls of one server refused at once, and a call of a sub-agent; (e) a browser that never finishes, and a sign-in cancelled with Esc; (f) the same calls in print mode. Each case holds the screens, the peer's log and the tool result. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a call answered 401 that no refresh mends, then the shell shows the recorded question. Given a no or Esc, then the call fails with the recorded text and the server's other tools still work. Verify: a test at AS2 compares the fixture.
- [ ] AC3 Given a yes, then the browser command starts once, the call is made exactly once more after the sign-in, and its result reaches the Model. Verify: a test at AS2 compares the fixture and counts the calls in the peer's log.
- [ ] AC4 Given a call that lacks a scope, then the question names the scope, the sign-in asks for it beside the scopes it has, and the call is made once more. A scope text that cannot be shown on one line is never put into the question. Verify: a test at AS2 compares the fixture.
- [ ] AC5 Given a server that refuses again after the new sign-in, then no second question for the same scope comes in that Session. Given two refused calls at once, then one question serves both. Verify: a test at AS2 compares cases (c) and (d).
- [ ] AC6 Given a sign-in that fails or is cancelled, then the earlier stored sign-in is as case (e) records, and the call fails. Verify: a test at AS2 reads the store with an in-memory protector.
- [ ] AC7 Given print mode, or a Session where nobody can answer, then no question comes, no browser starts and the call fails as case (f) records. Verify: a test at AS5 compares the fixture.
- [ ] AC8 The ledger row of R60 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, and the row of R8 loses the sign-in after a 401 from its gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell on conhost with the mock Provider, and the peer of ticket 20 (AS5), which gets answers that refuse a call.

## Edge cases to pin

- The call is made once more only when the server refused it. A call that the server may have run is never sent again.
- A server with a fixed `Authorization` header in its entry is never signed in to, so its 401 asks nothing.

## Scope

Owns: mcp/oauth-question.
Touches shared: the questions of the shell (one more source).
Out of scope: the vendor's connectors (R34), the sign-in tools that the Model calls (56) and the sign-in in `/mcp` (58).

## Open questions

None.
