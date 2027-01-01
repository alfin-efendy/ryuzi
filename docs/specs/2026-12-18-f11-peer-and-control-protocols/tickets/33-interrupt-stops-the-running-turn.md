---
id: f11-peer-and-control-protocols/33
type: story
title: "interrupt stops the running Turn"
status: ready-for-agent
blocked_by: [02]
covers: [R42]
areas: [control/interrupt]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: interrupt stops the running Turn

## Outcome

`interrupt` stops the running Turn, idle or during a stream, answers at once with `still_queued` `[]`, and the run goes on with the next user record. Demo path: hold a reply after 3 of its 7 events, write `interrupt`, then write a second user record.

## Why

Ryuzi has no `interrupt` over the control protocol. The reference's behaviour is already recorded in `tests/fixtures/protocols/stream-json-control-requests.json`: the case "initialize, set_permission_mode, an unknown subtype, and interrupts idle and during a held stream" and the case "interrupt, then a second user message". Spec: f11-peer-and-control-protocols R42.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines and the single writer of `control_response`, one reply per request and correlated by `request_id` (from 02). A request that the client writes while a Turn is running must reach its handler before the Turn ends.
- The interrupt that Ctrl+C gives a print Turn: it ends the Turn as interrupted, writes the partial reply marked aborted, the interruption marker and an `error_during_execution` result (existing).
Produces (exact, because 66 builds on it):
- `interrupt` over the control protocol, with its reply that names what still waits: the member `still_queued`, which is empty in this ticket.

## Acceptance criteria

- [ ] AC1 Given a stream-json print run in which no user record was written yet, when the client writes `{"type":"control_request","request_id":"req-int-idle","request":{"subtype":"interrupt"}}`, then exactly one line follows on stdout, `{"type":"control_response","response":{"subtype":"success","request_id":"req-int-idle","response":{"still_queued":[]}}}`, and the first `system/init` is written only after the first user record. Verify: a test at AS1 compares the `req-int-idle` step of the fixture.
- [ ] AC2 Given the user record "Say hello." whose reply the mock Provider holds after 3 of its 7 events (the text `Hello `), when the client writes `interrupt` with the `request_id` `req-int-1`, then these lines follow in this order: the `control_response` with `still_queued` `[]`; an `assistant` record whose content is the one text block `Hello ` with `"aborted": true`; a `user` record whose content is the one text block `[Request interrupted by user]`; a `result` record with subtype `error_during_execution`, `is_error` true and `terminal_reason` `aborted_streaming`. After end of input the process exits 1. The Turn ends once. Verify: a test at AS1 compares the `req-int-1` step of the fixture, the record shapes of F01 by the keys the fixture lists.
- [ ] AC3 Given the interrupted Turn of AC2 and then the user record "Say hello again.", when it is written, then a new Turn starts: `system/init` is written again, the reply `Mock reply.` follows, the `result` has subtype `success` and `num_turns` 1, and after end of input the process exits 0. Verify: a test at AS1 compares the case "interrupt, then a second user message".
- [ ] AC4 Given the Provider request of the Turn in AC3, then its history holds the assistant text `Hello ` and a user message whose text blocks are `[Request interrupted by user]\n` and `Say hello again.`. The marker is a short functional text that ADR 0025 keeps. The reminder text that the reference puts before "Say hello." is prose sent to the Provider, so Ryuzi writes it in its own words and the test compares its place and the blocks around it, not its wording. Verify: a test at AS1 reads the second request's body.
- [ ] AC5 The ledger row of R42 in `ledger.md` names the new tests as proof, and its gap names only the queued messages (`still_queued` with entries and `cancel_queued`, ticket 66), `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider (`tools/mock-provider`, with `--manual-ticks` to hold a reply), observed through each `control_response`, its `request_id` and the records around it.

## Edge cases to pin

- The `control_response` is written before the partial `assistant` record (the fixture's note on the held case).
- The exit status follows the last result: 1 after an error result, 0 after a success.

## Scope

Owns: control/interrupt.
Touches shared: the print Turn loop and its stdin reading. Print mode reads stdin on a thread of its own while a Turn runs, and keeps what it read for the next Turn (`Input` in `apps/cli/src/adapters/input/print/records.rs`). If the reader of 02 hands a request over only between Turns, handing it over during a Turn is part of this ticket.
Out of scope: Escape in the shell (F02), an interrupt during a tool call (the fixture's coverage lists it as not covered), the member `cancel_queued` and the queued messages that `still_queued` lists, which 66 builds, and the `reason` member of the request (not recorded).

## Hints (may be stale)

The existing Ctrl+C path is in `apps/cli/src/adapters/input/print.rs` (`Interrupt`) and its tests in `apps/cli/tests/print_interrupt.rs` (`ctrl_c_marks_only_the_received_stream_json_text_aborted`).

## Open questions

None.
