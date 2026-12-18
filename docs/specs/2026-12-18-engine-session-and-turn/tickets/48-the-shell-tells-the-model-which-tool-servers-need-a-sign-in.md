---
id: engine-session-and-turn/48
type: story
title: "The shell tells the Model which tool servers need a sign-in"
status: draft
blocked_by: [31, 52]
covers: [R20, SC1, SC2, SC4, R21, R22]
areas: [engine/session-assembly, engine/chat-context, shell/turn]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 48: The shell tells the Model which tool servers need a sign-in

## Outcome

In the shell, the first request sent after the tool servers have started tells the Model which of them need a sign-in, with the comparator's text for an interactive Session. The first prompt does not wait for the tool servers. Print mode is unchanged. Demo path: launch the shell against the mock Provider with one HTTP tool server that needs a sign-in, wait for the startup, send a prompt, and read the text in the recorded request.

## Why

The last drift of the spec's table: the shell takes its snapshot of these servers before they start, so the Model is never told. Spec: engine-session-and-turn R20, SC1, SC2, SC4, R21, R22; D21, D35. It waits for the spike 31 (Q1).

## Interfaces

Consumes (exists at this ticket's base):
- With a background start, the Session gives the client a startup to poll, and one Session step for the client to call when the startup completes (from 36)
- The answer to 31, recorded in the spec's Decision log, and its fixture under `tests/fixtures/protocols/` (from 31)
Produces (exact):
- The Session step that follows the startup refreshes what the Model is told about servers that need a sign-in, and the next request carries it.

## Acceptance criteria

- [ ] AC1 Given the shell with one tool server that needs a sign-in, when the first request after the startup completes goes out, then it carries the comparator's interactive text at the place 31's fixture records. Verify: a new shell test that replays the fixture.
- [ ] AC2 Kept only if 31's fixture shows that a request sent before the startup completes carries no such text; dropped when 48 is restated otherwise. Given a prompt submitted before the startup completes, then it is sent at once, and its request carries no such text. Verify: the same test, first prompt.

## Test seam

A shell test against a recording Provider, replaying 31's fixture. Print mode's test of `tests/fixtures/protocols/mcp-http-auth-discovery-print.json` guards print mode, unchanged (SC1). This drift fix is a chain of its own, which this ticket ends, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds this ticket before main fast-forwards to it (SC2, R22).

## Scope

Owns: engine/session-assembly, engine/chat-context, shell/turn.
Touches shared: `crates/ryuzi-engine/src/application/chat.rs` (the snapshot that `Chat::offer` takes); the Session step of 36 and the assembly's module, which the drift stories 43, 44 and 50 to 52 change before it. That shared module is the reason for the edge to 52, the last of them; 48 needs no code of 52.
Out of scope: print mode's text; a sign-in step inside a Turn (D24).

## Hints (may be stale)

- `Chat::offer` takes the snapshot of servers that need a sign-in; print mode calls it after its tool servers start, the shell before. See `docs/specs/2026-12-18-engine-session-and-turn/research/shell.md`, section 5, item 9.

## Open questions

- Which text, from which request on, and whether R20 stands at all: waits for 31. AC1 is restated against 31's fixture once it is answered; if 31 finds no text, this ticket is cancelled.
