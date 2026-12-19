---
id: engine-session-and-turn/48
type: story
title: "The shell offers the sign-in tools of tool servers that need a sign-in"
status: done
blocked_by: [52]
covers: [R20, SC1, SC2, SC4, R21, R22]
areas: [engine/session-assembly, engine/chat-context, shell/turn/tool-server-discovery]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 48: The shell offers the sign-in tools of tool servers that need a sign-in

## Outcome

In the shell, a tool server that needs a sign-in offers two sign-in tools, `mcp__<server>__authenticate` and `mcp__<server>__complete_authentication`, as deferred tools. The Model learns of them as `tests/fixtures/protocols/mcp-http-auth-discovery-120x40.json` records. The first prompt does not wait for the tool servers, and print mode is unchanged. Demo path: launch the shell against the mock Provider with one HTTP tool server that needs a sign-in, wait for the startup, send a prompt, and read the two tool names in the deferred-tool list of the recorded request.

## Why

The tool-server sign-in drift of the spec's table: the shell takes its snapshot of these servers before they start, so the Model is never told. Spec: engine-session-and-turn R20, SC1, SC2, SC4, R21, R22; D35, D50.

## Interfaces

Consumes (exists at this ticket's base):
- With a background start, the Session gives the client a startup to poll, and one Session step for the client to call when the startup completes (from 36)
- The fixture `tests/fixtures/protocols/mcp-http-auth-discovery-120x40.json` (existing, recorded by 31)
- Deferred tools, ToolSearch, the deferred-tool list of the context message, the announcement of tools that become available, and the text for servers that are still connecting (existing)
Produces (exact):
- For each tool server that needs a sign-in, the shell's Session offers `mcp__<server>__authenticate` and `mcp__<server>__complete_authentication` as deferred tools, with the input schemas the fixture records. The Session step that follows the startup adds them, and the next request announces them.

## Acceptance criteria

- [ ] AC1 Given the shell with one HTTP tool server that needs a sign-in and a startup that completes before the first prompt, when the first prompt's request goes out, then the deferred-tool list of its context message ends with the two sign-in tools, in the fixture's order (`fast-start`). Verify: a new shell test that replays the fixture.
- [ ] AC2 Given a first prompt submitted while that server is still connecting, when its request goes out, then the request is sent at once and says the server is still connecting. When the first request after the startup completes goes out, then it adds one system message after the user prompt that announces the two tools. The request after that adds nothing more (`slow-start`). Verify: the same test, a second case.
- [ ] AC3 Given either case, then no system block and no message carries print mode's text about servers that need a sign-in. The system blocks and the tools array are equal in every main request of the run. Verify: the same test.
- [ ] AC4 Given a ToolSearch call that selects the two tools, when its result comes back, then the next request's tools array holds both, with the names and the input schemas the fixture records under `deferredSignInTools` and loaded as deferred tools. Verify: the same test, a third case (`search`).
- [ ] AC5 Given a call to `mcp__<server>__authenticate`, then it starts the server's sign-in and answers with the address to open. Given a call to `mcp__<server>__complete_authentication` with a `callback_url`, then it finishes the sign-in, and the server's own tools become available. Verify: a test against `tools/mcp-peer --auth` with a script as the browser.
- [ ] AC6 Given print mode with the same server, then its request carries print mode's text as before and offers no sign-in tool. Verify: print mode's existing test of `tests/fixtures/protocols/mcp-http-auth-discovery-print.json`, unchanged.

## Test seam

A shell test against a recording Provider, replaying the fixture's `fast-start`, `slow-start` and `search` cases (AC1 to AC4), and a test against the sign-in peer for AC5. The test compares the tool names, the input schemas, the place of each text and the order of the requests. It does not compare the wording of the tool descriptions, of the tool results or of the announcing texts, which is Ryuzi's own (ADR 0079). The existing tests guard the rest (SC1). This drift fix is a chain of its own, which this ticket ends, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds this ticket before main fast-forwards to it (SC2, R22).

## Edge cases to pin

- The fixture records no call of either sign-in tool. AC5 follows R20 and the sign-in that Ryuzi builds for tool servers. If that sign-in (registration, authorization request, callback and token, f11-peer-and-control-protocols/20) is not on this ticket's base, build AC1 to AC4 and AC6, stop before AC5 and report.
- A sign-in step inside a Turn is out of scope (D24). If a sign-in tool needs an answer from the client, such as a dialog or a browser that the shell opens, stop before AC5 and report.
- The tool names and the input schemas are protocol and are kept (ADR 0037). The descriptions, the tool results and the announcing texts carry the facts and order of the fixture in Ryuzi's own words, and none copies the fixture's text (ADR 0079).
- The fixture covers one server. Several servers, a server that needs a sign-in beside one that connects, a stored token and a server that signs in later are not recorded. Each server gets its own pair of tools, and nothing else is pinned for them.

## Scope

Owns: engine/session-assembly, engine/chat-context, shell/turn/tool-server-discovery.
Touches shared: `crates/ryuzi-engine/src/application/chat.rs` (the snapshot that `Chat::offer` takes); the Session step of 36 and the assembly's module, which the drift stories 43, 44 and 50 to 52 change before it. That shared module is the reason for the edge to 52, the last of them; 48 needs no code of 52.
Out of scope: print mode's text; a sign-in step inside a Turn (D24); the `/mcp` panel's sign-in.

## Hints (may be stale)

- `Chat::offer` takes the snapshot of servers that need a sign-in; print mode calls it after its tool servers start, the shell before. See `docs/specs/2026-12-18-engine-session-and-turn/research/shell.md`, section 5, item 9.
- The servers that need a sign-in are collected in `crates/ryuzi-engine/src/adapters/output/mcp.rs` (`needs_auth`) and read through `mcp_needs_auth` in `crates/ryuzi-engine/src/application/tools/mcp.rs`, which also words the still-connecting text.
- The announcement of tools that become available is `NOW_AVAILABLE` in `crates/ryuzi-engine/src/application/tools/tool_search.rs`.
- The fixture's `identity.undecided` names the texts whose wording is Ryuzi's own.

## Open questions

None. AC5 is open: f11-peer-and-control-protocols/20 (registration, authorization request, callback and token) was not on this ticket's base, so AC1 to AC4 and AC6 landed and AC5 follows that ticket (orchestrator ruling, 2026-12-19, in the run ledger). Until then a call to either sign-in tool fails plainly (`tools.rs` test of the shell sign-in call).
