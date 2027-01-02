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
- The stream-json input reader of print mode, which reads a `control_request` line as unsupported input and refuses the run with `ryuzi: unsupported invocation` (`apps/cli/src/adapters/input/print/records.rs`, existing).
- The malformed-line rule of F01: a line that is not JSON ends the run at once with exit 1 and the one stderr line `Error parsing streaming input line (type=<type or unknown>, <n> chars): <error name>` (`tests/fixtures/print/stream-json-input.json`, `apps/cli/tests/stream_json.rs::stream_json_input_with_a_malformed_line_sends_nothing`, existing).
Produces:
- The reader of `control_request` lines (subtype, `request_id`, payload) and the single writer of `control_response` (`success` or `error`) that carries the request's `request_id`; a later subtype ticket registers its handler there and never writes a reply itself.
- For each request a handler has in flight, a cancel signal that a `control_cancel_request` with the same `request_id` sets. A `control_cancel_request` or a `control_response` whose `request_id` matches no request in flight and no request Ryuzi sent has no effect.

## Acceptance criteria

- [ ] AC1 Given a stream-json print run, when the client writes `{"type":"control_request","request_id":"req-unknown-1","request":{"subtype":"no_such_subtype"}}`, then exactly one line is written for it, `{"type":"control_response","response":{"subtype":"error","request_id":"req-unknown-1","error":"Unsupported control request subtype: no_such_subtype","error_code":"unsupported_request"}}`, and the run goes on. The text is kept verbatim: it names no product and it is a short functional text (ADR 0037, ADR 0025). Verify: a test at AS1 sends that one request and compares the line with the step `req-unknown-1` of the first case of `tests/fixtures/protocols/stream-json-control-requests.json`. The other steps of that case need subtypes that later tickets build, so this ticket does not compare them.
- [ ] AC2 Given a `control_response` line whose `request_id` nobody sent, when the run reads it with no request pending, then nothing is written for it, no Turn starts, and the run ends as a run without that line does. Verify: a test at AS1 compares stdout, stderr and the exit status with those of the recording of AC3. The reference does the same by static reading: its reader returns from the `control_response` branch when no pending request has that id (`chunk-f1f52pf1.js`, the branch that calls `settleUnknownResponse`).
- [x] AC3 The behaviour of the reference is recorded: `tests/fixtures/protocols/stream-json-control-envelope-print.json` holds a `control_cancel_request` and a `control_response` for unknown ids and the lines of AC7 and AC8, each alone or beside a user record, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC4 Given a `control_cancel_request` whose `request_id` matches no request in flight, then nothing is written for it, as the recording of AC3 shows. Given a test handler in flight for `request_id` X and a `control_cancel_request` with `request_id` X, then the handler's cancel signal is set once. Verify: the first case is a test at AS1 that compares the new fixture. The second is a unit test of the reader with a handler that waits for its cancel signal.
- [ ] AC5 Given a handler registered for a subtype, when a `control_request` of that subtype with `request_id` X arrives and the handler returns an object, then exactly one `{"type":"control_response","response":{"subtype":"success","request_id":"X","response":<that object>}}` is written. When the handler returns an error text and a code, then exactly one `error` response with `request_id` X, `error` and `error_code` is written. Verify: a unit test of the reader with test handlers.
- [ ] AC6 The ledger row of R40 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC7 Given a `control_request` line without a `request` member, or with `request` null, then stderr is `Error: Missing request on control_request` and the exit status is 1, as the recording of AC3 shows. Lines before it are handled first, and a user record before it still gets its result (case `no-request-after-user`). A `request` that is a string, or an object without `subtype`, gets the error `Unsupported control request subtype: undefined` and the run goes on (cases `request-string` and `request-empty-object`). Verify: a test at AS1 compares the new fixture.
- [ ] AC8 Given a line `{"type":"update_environment_variables","variables":{"LANG":"C"}}`, then no variable of Ryuzi or of a process it starts changes and the run goes on. With a string `request_id` exactly one `control_response` of subtype `success` with `{"applied":[]}` follows. Given `variables` that is no object of strings, or no `variables` member, then the reply is the error `update_environment_variables: variables must be an object of string values`, with no `error_code`. Without a string `request_id` nothing is written, also for bad `variables`. The reference takes only its own sign-in tokens from this line, and a credential that a host manages is R53, deferred, so Ryuzi applies no name. Verify: a test at AS1 compares the new fixture (cases `env-*`) and prints the variable from a hook.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it. AC4 (second case) and AC5 use a unit test of the reader and writer, because no subtype exists at this ticket's base that stays in flight or answers `success`.

## Edge cases to pin

- A `control_request` without `request_id` gets a reply without `request_id`. A numeric `request_id` is echoed as a number. The same id sent twice is answered twice (cases `request-no-id`, `request-id-number` and `unknown-subtype-twice-same-id`).
- A numeric `subtype` is named in the error text (case `request-subtype-number`).
- A `control_cancel_request` or `control_response` with a missing member writes nothing, and so does a line of an unknown `type` (cases `cancel-no-id`, `response-no-member` and `unknown-type`).

## Scope

Owns: control/envelope.
Touches shared: none.
Out of scope: the subtypes other than the envelope (the tickets of R41 to R52), the record shapes (F01), the malformed-line exit (F01, built), the sign-in tokens of `update_environment_variables` (R53, deferred), and a reply after stdin closed while a request waits for the client (`can_use_tool`, the ticket of R43).

## Hints (may be stale)

- The reference's reader of a client's `control_cancel_request` aborts the handler registered under that id and does nothing for an unknown id (`chunk-jweyq8hm.js`, the `control_cancel_request` branch). A `control_request` without a `request_id` is still answered (case `request-no-id` of the new fixture).

## Open questions

None.
