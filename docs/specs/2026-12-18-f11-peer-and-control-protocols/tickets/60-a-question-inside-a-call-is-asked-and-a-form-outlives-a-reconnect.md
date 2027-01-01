---
id: f11-peer-and-control-protocols/60
type: story
title: "A question inside a call's answer is asked, and a form outlives a reconnect"
status: ready-for-agent
blocked_by: [13]
covers: [R15]
areas: [mcp/elicitation-calls]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 60: A question inside a call's answer is asked, and a form outlives a reconnect

## Outcome

A server that answers a call with "open this address first", or with a question inside the call's result, gets its answer from the user or the client, and a form that is open stays open while the connection comes back. Demo path: let a peer answer a call with error -32042 and an address, accept the question in the shell, and read the result of the repeated call.

## Why

Ticket 13 builds the question that a server asks with `elicitation/create`. Three other forms are left, and the reference mended how a form lives:

- A call answered with error -32042 (URL elicitation required). The reference asks about each address and makes the call again, at most three times (chunk-bh762e2f.js: "returned -32042 but no valid elicitations in error data").
- A question inside a call's result, of protocol revision 2026-07-28. `tests/fixtures/background/bg-mcp-question-120x40.json` (`tty-question`) records its form in the shell, and Ryuzi answers it with `cancel` in every mode (`cancelled_question` in `crates/ryuzi-engine/src/adapters/output/mcp.rs`).
- `notifications/elicitation/complete`, which ends an open address question and makes stream-json write `system/elicitation_complete`. f01-cli-and-print D30 leaves that record to the sender of this family.
- 2.1.348: "Fixed forms from MCP servers: some were cancelled after a sign-in or reconnect, the first stayed open after the server cancelled it, and HTTP tool calls timed out after 60 seconds while one was open". 2.1.341 adds "your answer to a server's question sometimes being lost", and 2.1.353 that a call no longer fails "while waiting for you to answer its question" when only the notification stream dropped. Ryuzi's HTTP client has the same limit of 60 seconds for the head of an answer.
- The entry field `bareElicitationCapability` exists for a server that refuses the capability with members (chunk-bh762e2f.js: "Set "bareElicitationCapability": true for it").

Spec: f11-peer-and-control-protocols R15.

## Interfaces

Consumes (exists at this ticket's base):
- The form and the address question in the shell, and the `elicitation` control request with its reply (from 13).
- The call that is made again after a question inside its result (existing, `call_for` in `crates/ryuzi-engine/src/adapters/output/mcp.rs`).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-elicitation-calls-120x40.json for the shell and tests/fixtures/protocols/mcp-elicitation-calls-print.json for stream-json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`. The cases are (a) a call answered with -32042 and one address, two addresses, none, and four times in a row, each accepted, declined and cancelled; (b) `notifications/elicitation/complete` for an open question and for an unknown one; (c) a question inside a call's result; (d) a form that is open while the server's stream ends and comes back, and while the user signs in again; (e) two open forms of which the server cancels the first; (f) a form that stays open for 70 seconds during an HTTP call, and with an entry `timeout` of 10 seconds; (g) the capabilities sent with `bareElicitationCapability`. Verify: manual: the fixtures exist, `make docs-check` accepts them, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given -32042 with addresses, then the user or the client is asked about each, and after accepting the call is made again, at most three times. Given a decline, then the result is `URL elicitation was declined by the user. The tool "<tool>" could not complete because it requires the user to open a URL.` Verify: a test at AS2 and a test at AS5 compare the fixtures.
- [ ] AC3 Given `notifications/elicitation/complete`, then the open question closes as recorded, and a stream-json run writes `system/elicitation_complete` with `mcp_server_name` and `elicitation_id`. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given a question inside a call's result, then the shell shows its form and a stream-json client gets an `elicitation` request, and the answer goes back with the repeated call. Print mode without such a client still cancels it, as `apps/cli/tests/print/mcp_questions.rs` shows. Verify: a test at AS2 and a test at AS5 compare the fixtures.
- [ ] AC5 Given an open form, when the connection ends and comes back or the user signs in, then the form stays and its answer reaches the server as recorded. When the server cancels the question, then that form closes, also when it is the first of two. Verify: a test at AS2 compares cases (d) and (e) and reads the peer's log.
- [ ] AC6 Given a form that is open during a call, then neither the limit of 60 seconds nor the entry's `timeout` ends the call before the answer, as (f) records. Verify: a unit test beside the HTTP client with the limit shortened, as `HEAD_LIMIT` is today.
- [ ] AC7 Given an entry with `bareElicitationCapability` `true`, then the client sends the capability as (g) records, `{}` in the source of 2.1.337. Verify: a test at AS5 compares the fixture.
- [ ] AC8 The ledger row of R15 in `ledger.md` has the state `delivered` with the tests of 13 and of this ticket as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec for the shell and AS5 for stream-json, with a test-local peer that asks the questions and logs the answers.

## Scope

Owns: mcp/elicitation-calls.
Touches shared: the HTTP client's limits of a call (they stop while a question is open).
Out of scope: the keys Ctrl+C and Ctrl+D in a form (f02/R59), the draft's cursor while a form waits (F02), the question of a call that runs as a Task in the background (F12), and the hook events (F10).

## Open questions

None.
