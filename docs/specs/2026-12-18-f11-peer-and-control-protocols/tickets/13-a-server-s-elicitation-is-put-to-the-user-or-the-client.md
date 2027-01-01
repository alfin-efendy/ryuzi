---
id: f11-peer-and-control-protocols/13
type: story
title: "A server's elicitation is put to the user or the client"
status: ready-for-agent
blocked_by: [02]
covers: [R15]
areas: [mcp/elicitation]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: A server's elicitation is put to the user or the client

## Outcome

A server's `elicitation/create` request (form mode and URL mode) is put to the user in the shell, or to a programmatic client as an `elicitation` control request, and the answer goes back to the server. Demo path: run a stream-json print run against a peer whose tool asks for a form value, read the `elicitation` control request on stdout and answer it.

## Why

Ryuzi declares the `elicitation` capability in `initialize` (`crates/ryuzi-engine/src/adapters/output/mcp.rs`) but answers `elicitation/create` with -32601, and no fixture records that request. `tests/fixtures/background/bg-mcp-question-120x40.json` (`tty-question`) records the shell's form for a question that comes inside a call's result, which ticket 60 builds with the same form. Spec: f11-peer-and-control-protocols R15.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines (subtype, `request_id`, payload) and the single writer of `control_response` (`success` or `error`) that carries the request's `request_id` (from 02).
- The MCP client's handling of a request that a server sends to the client, as it answers `roots/list` today (existing).
Produces (exact, because a client written against the reference parses it):
- The `control_request` that Ryuzi writes to stdout with a new `request_id` and `request.subtype` `elicitation`. Its keys are `mcp_server_name` and `message` (both required), and `mode` (`form` or `url`), `url`, `elicitation_id`, `requested_schema` and `property_order` (all optional).
- The client's answer, a `control_response` matched to that request by `request_id`: `action` is `accept`, `decline` or `cancel`, and `content` is an optional object.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a server's `elicitation/create` is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder and through the harness (print mode and a terminal, on loopback). The cases are (a) the shell, form mode answered with accept, decline and cancel, and URL mode, and form mode while the user types a prompt: with text in the composer when the request comes, and with the form put off by Esc and text typed while it waits; (b) print mode with `--input-format stream-json`, form and URL mode: the control request the reference writes, and what the run does when stdin closes with the request unanswered; (c) print mode without stream-json input. The harness writes stdin before the run and the request's `request_id` is not known beforehand, so (b) records no accept reply. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a form-mode request in a stream-json print run, then Ryuzi writes one `elicitation` control request with the keys of recording (b) and a new `request_id`, and the run waits for the reply. Verify: a test at AS5 compares fixture (b).
- [ ] AC3 Given a URL-mode request, then the control request has `mode` `url`, `url` and `elicitation_id` as recorded. Verify: a test at AS5 compares fixture (b).
- [ ] AC4 Given the client answers with `accept` and a `content` object, with `decline`, or with `cancel`, and the request's `request_id`, then the server receives a result with that `action` (and the `content` for accept) and the Turn goes on. Given a reply with another `request_id`, then nothing changes. Verify: a test at AS5 with a controlled client. The reply keys are those of the reference's source (`chunk-9p64a4yc.js`, the schema of the elicitation reply), because no recording shows an accept reply.
- [ ] AC5 Given a request in the shell, then the screens and keys equal fixture (a), and accept, decline and cancel are each sent back to the server. Verify: a test at AS2 compares fixture (a), with the identity substitutions of ADR 0003.
- [ ] AC6 Given a print run that no client can answer (recording (c), and recording (b) after stdin closes), then the server gets the recorded outcome and the run goes on, as ADR 0063 requires of a client that declared no way to answer. Verify: a test at AS5 compares fixtures (b) and (c).
- [ ] AC7 The ledger row of R15 in `ledger.md` names the new tests as proof, and its gap names only what ticket 60 builds. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC8 Given a form that waits while the user types in the composer, then the text, the cursor and the focus stay in the composer as recorded, and the cursor does not jump at a redraw of the form. 2.1.346 fixed "the cursor jumping out of the prompt while you type when an MCP server's form is waiting", and Ryuzi does not copy that fault. Verify: a test at AS2 reads the cursor's cell after each typed letter.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests it receives and the records Ryuzi writes. `tools/mcp-peer` never sends a request to the client, so these tests use a test-local peer that sends `elicitation/create` and logs the answer, as `list_changed_peer` in `apps/cli/tests/common/mcp.rs` serves a recorded peer. AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen.

## Scope

Owns: mcp/elicitation.
Touches shared: the control envelope of 02 (the outgoing request and the match of its reply, if 02 does not already provide them).
Out of scope: leaving the form with Ctrl+C or Ctrl+D twice (f02-terminal-interaction/151, for which this form is one more case), a call answered with -32042, a question inside a call's result, `notifications/elicitation/complete` with the record `system/elicitation_complete`, and a form over a reconnect (60), the elicitation hook events (F10), and the optional request keys `title`, `display_name` and `description`, which the reference fills from a server's `_meta` member named after the vendor.

## Hints (may be stale)

- The request and reply schemas are in `chunk-9p64a4yc.js`, at `subtype:x("elicitation")` and the schema that follows it.

## Open questions

None.
