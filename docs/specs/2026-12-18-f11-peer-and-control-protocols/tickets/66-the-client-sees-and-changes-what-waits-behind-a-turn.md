---
id: f11-peer-and-control-protocols/66
type: story
title: "The client sees and changes what waits behind a Turn"
status: ready-for-agent
blocked_by: [33]
covers: [R42, R50]
areas: [control/queue]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 66: The client sees and changes what waits behind a Turn

## Outcome

`interrupt` tells the client which of its messages still wait, and the client edits one (`update_queued_message`), drops one (`cancel_async_message`) or cancels all of them with the interrupt. Demo path: queue two user records behind a held Turn, write `cancel_async_message` for the second and see the first run alone.

## Why

Nothing records the queue in these requests. Ryuzi has the queue: print mode with stream-json input reads stdin while a Turn runs and keeps the user records for the Turn after it (`Input` in `apps/cli/src/adapters/input/print/records.rs`). What is missing is the message's own ID and the requests. Spec: f11-peer-and-control-protocols R42, R50.

## Interfaces

Consumes (exists at this ticket's base):
- `interrupt` over the control protocol, with its reply that names what still waits (from 33)
- The user records that wait behind a Turn, and how they join into one prompt (existing, `tests/fixtures/print/stream-json-input-batching.json`).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as the fixture tests/fixtures/protocols/stream-json-control-queue.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: a stream-json client on piped stdin and stdout, the scripted mock Provider on loopback, no sign-in and nothing read from the user's home. Each user record has a `uuid` of the client's. The cases are `update_queued_message` and `cancel_async_message` (`message_uuid`) for one of two records queued behind a held Turn, for an unknown ID and for a message that runs already; and `interrupt` with one and with two records queued, without and with `cancel_queued` `true`, and with a record that has no `uuid`. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `interrupt` while user records wait, then the reply lists their IDs under `still_queued`, in their order, and they run as the next Turn as they do without the request. With `cancel_queued` `true` the reply lists them under `cancelled`, `still_queued` is empty and none of them runs (`chunk-9p64a4yc.js`, the member's description). Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `update_queued_message`, then the waiting message runs with its new text and keeps its place and its ID. Given `cancel_async_message`, then it never runs, and the reply names `message_uuid` and whether it was cancelled. Verify: a test at AS1 compares the fixture and reads the next request.
- [ ] AC4 Given an unknown ID or a message that runs already, then the reply is the recorded one and nothing changes. Verify: a test at AS1 compares the fixture.
- [ ] AC5 The ledger row of R42 has the state `delivered` with the new tests as proof and no gap, and the row of R50 loses these requests from its gap. `make docs-index` was run and its `index.md` is committed. Verify: read both rows, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider (`tools/mock-provider`, with `--manual-ticks` to hold a reply), observed through each `control_response`, its `request_id` and the request bodies.

## Edge cases to pin

- A request that arrives between the end of a Turn and the start of the next: it finds the message or it does not, and never changes one that was sent.
- `--replay-user-messages` shows a cancelled message as the fixture has it.

## Scope

Owns: control/queue.
Touches shared: the reader of the user records (each one keeps its ID).
Out of scope: queued prompts in the shell (f05-turns-and-streaming/14) and the other requests of R50 (41, 65).

## Open questions

None.
