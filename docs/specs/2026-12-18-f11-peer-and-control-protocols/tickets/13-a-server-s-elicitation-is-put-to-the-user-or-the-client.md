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

A server's `elicitation/create` (form and URL mode) is put to the user in the shell, or to a programmatic client as the `elicitation` control request, and the answer goes back to the server. Demo path: call a peer tool that asks for a form value and answer it.

## Why

Nothing records an elicitation; Ryuzi declares the capability and answers `elicitation/create` with -32601. Spec: f11-peer-and-control-protocols R15.

## Interfaces

Consumes (exists at this ticket's base):
- The control reader and reply writer of ticket 02: one `control_response` per `control_request`, correlated by `request_id`.
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for an `elicitation/create` request in form mode and in URL mode, in the shell and in print mode is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a form-mode request in print mode with a stream-json client, then the client receives an `elicitation` control request and its answer goes back to the server. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given a request in the shell, then the user sees the prompt as recorded and accept, decline and cancel are sent back. Verify: a test at AS2 compares the fixture.
- [ ] AC4 Given a print run without a client that can answer, then the request ends with the recorded non-interactive outcome (ADR 0063). Verify: a test at AS5 compares the fixture.
- [ ] AC5 The ledger row of R15 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes. AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen.

## Scope

Owns: mcp/elicitation.
Touches shared: none.
Out of scope: the elicitation hook events (F10) and `system/elicitation_complete` (F01).

## Open questions

None.
