---
id: f11-peer-and-control-protocols/49
type: story
title: "A change of a server's tools is never missed"
status: ready-for-agent
blocked_by: []
covers: [R13]
areas: [mcp/list-changes]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 49: A change of a server's tools is never missed

## Outcome

When a tool server changes its tools, the next request offers the new ones: also when the server never declared that it announces changes, when the change comes while the first list is still loading, and after the server closed its notification stream. Demo path: run a print turn against `tools/mcp-peer` with `--list-changed-at 1 --tools-after-change echo,approve` and without `--declare-list-changed`, and read the second request's announcement of `approve`.

## Why

Three entries of the reference's changelog mend this, and Ryuzi has each fault (read in its code):

- 2.1.346: "Fixed Claude not seeing changes to an MCP server's tools until it reconnects, when the server doesn't declare `tools.listChanged`". Ryuzi follows the older rule on purpose: both transports react only to a server that declared `listChanged` `true` (`crates/ryuzi-engine/src/adapters/output/mcp.rs`, `crates/ryuzi-engine/src/adapters/output/mcp/http.rs`), and `list_change_of_an_undeclared_server_gets_no_reaction` pins it. ADR 0037 (amendment of 2026-12-17 on a changed tool list, as amended 2027-01-01) now follows the new rule.
- 2.1.347: "Fixed MCP tools missing or out of date for a whole session when an HTTP server's first list of them is cut off, or they change while Claude Code loads them". In Ryuzi a cut first list fails the server for the Session, and `Mark::note` drops a notification that arrives before the first list is complete.
- 2.1.353: "Fixed MCP tool list changes being missed while a tool call started just after the server connected was running, and new tools disappearing when an older tool list arrived late".

Ryuzi also does not open a `GET` stream again that the server ended, so every later change is missed. Spec: f11-peer-and-control-protocols R13.

## Interfaces

Consumes (exists at this ticket's base):
- The listing after a change, its mark and the place where a call takes the new list up (`Mark`, `Relisted` in `crates/ryuzi-engine/src/adapters/output/mcp.rs`, existing).
- `tools/mcp-peer` with `--list-changed-at`, `--tools-after-change` and `--declare-list-changed` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-list-changes-print.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, over stdio and over Streamable HTTP. The cases are (a) a server that declares `listChanged` `false` and sends `notifications/tools/list_changed` during a call, and between two calls; (b) a notification while a call runs that started right after the connection; (c) a notification between two pages of the first `"tools/list"`; (d) a first `"tools/list"` answer whose body ends early, once and every time; (e) a `GET` stream that the server ends, a change after that, and a call that runs while no stream is open; (f) two changes in a row, where the answer to the first new listing arrives after the answer to the second; (g) a server of protocol revision 2026-07-28, which has no handshake: what the client sends to hear of changes (`subscriptions/listen` in chunk-841v65wt.js), and a change. Each case holds the peer's log and the tools that the next Provider request offers or announces. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a server that did not declare `listChanged`, when it sends the notification, then its tools are listed again and the next request announces the new ones, as case (a) records. Given a server without a handshake, then the client listens for its changes and follows one as case (g) records. Verify: a test at AS5 for each transport compares the fixture.
- [ ] AC3 Given a change during the first listing or during a call that started right after the connection, then the new tools reach the Model, as cases (b) and (c) record. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given a first list whose answer ends early once, then the server's tools are offered as case (d) records, and given one that ends early every time, then the server is shown as failed and the run goes on. Verify: a test at AS5 compares the fixture.
- [ ] AC5 Given a `GET` stream that the server ended, then a call that runs meanwhile returns its result, and a later change is seen as case (e) records. Verify: a test at AS5 compares the fixture.
- [ ] AC6 Given case (f), then the newer list stays. Verify: a unit test beside the client that answers the two listings in the wrong order.
- [ ] AC7 The tests that pin the old rule are replaced by AC2: `list_change_of_an_undeclared_server_gets_no_reaction` in `apps/cli/tests/mcp_http.rs` and the `undeclared` mode of the peer in `crates/ryuzi-engine/src/adapters/output/mcp/stdio.rs`. Verify: no test asserts that the notification of such a server is ignored, and `cargo test --test mcp_http` passes.
- [ ] AC8 The ledger row of R13 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests it receives and the requests of the mock Provider. Where `tools/mcp-peer` cannot play a case (a cut body, a late answer, a page), the tests use a test-local peer, as `list_changed_peer` in `apps/cli/tests/common/mcp.rs` does.

## Scope

Owns: mcp/list-changes.
Touches shared: `tools/mcp-peer` if an option is added for a case; its README then names it.
Out of scope: a tool that disappeared from the list, a new definition of a tool that is offered already, and the prompts and resources of a server, all named as open in ADR 0037; and RefreshMcpTools (18).

## Open questions

None.
