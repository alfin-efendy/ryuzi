---
id: f11-peer-and-control-protocols/02
type: story
title: "Control messages: each request gets one correlated reply"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [control/envelope]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Control messages: each request gets one correlated reply

## Outcome

A print run that reads `control_request` lines answers each with one `control_response` (`success` or `error`) that carries its `request_id`, refuses an unknown subtype with `unsupported_request`, and drops a pending request on `control_cancel_request`. Demo path: write a `control_request` with an unknown subtype to a stream-json print run and read the reply.

## Why

Ryuzi reads a `control_request` line as unsupported input and writes no `control_response`. Spec: f11-peer-and-control-protocols R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- The reader of `control_request` lines (subtype, `request_id`, payload) and the single writer of `control_response` (`success` or `error`) that carries the request's `request_id`; a later subtype ticket registers its handler there and never writes a reply itself.

## Acceptance criteria

- [ ] AC1 Given a stream-json print run, when the client writes a `control_request` with an unknown subtype, then exactly one `control_response` of subtype `error` with `error_code` `unsupported_request` and the same `request_id` is written, as `tests/fixtures/protocols/stream-json-control-requests.json` records. Verify: a test at AS1 compares the fixture.
- [ ] AC2 Given a `control_response` with a `request_id` nobody sent, or a reply after stdin closed while a request waits, then nothing reaches the Session and no uncorrelated result is written. Verify: a test at AS1 compares the fixture.
- [ ] AC3 The reference's behaviour for `control_cancel_request` and a malformed line is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given a pending request, when the client writes `control_cancel_request` with its `request_id`, then the request is withdrawn and the run goes on; given a malformed line, then it changes nothing, as recorded. Verify: a test at AS1 compares the new fixture.
- [ ] AC5 The ledger row of R40 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Scope

Owns: control/envelope.
Touches shared: none.
Out of scope: the subtypes other than the envelope (the tickets of R41 to R52), and the record shapes (F01).

## Open questions

None.
