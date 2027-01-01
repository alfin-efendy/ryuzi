---
id: f11-peer-and-control-protocols/41
type: story
title: "The client rewinds files and asks a side question"
status: draft
blocked_by: [02]
covers: [R50]
areas: [control/session]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: The client rewinds files and asks a side question

## Outcome

The client rewinds files (`rewind_files`) and asks a side question (`side_question`) over the control protocol. Demo path: let a print run write a file, write `rewind_files` with the ID of the prompt before it, and see the file gone.

## Why

Nothing records the two requests. The spec gives the row the request, its reply and its correlation and leaves the effect of each to its owner, and neither effect exists yet: `/btw` has no effect, `--rewind-files` is only parsed, and a print run takes no snapshot of a file. The other requests of the row are tickets 65 and 66. Spec: f11-peer-and-control-protocols R50.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines (subtype, `request_id`, payload) and the single writer of `control_response` (`success` or `error`) that carries the request's `request_id` (from 02)
- The side question of `/btw`, built by f05-turns-and-streaming/15 (not at this base).
- The rewind of files to a user message, built by f06-sessions-and-history/13, and the switch that makes a print run take snapshots, built by f08-actions-and-tools/18 (neither at this base).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the two requests is recorded as the fixture tests/fixtures/protocols/stream-json-control-session.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: a stream-json client on piped stdin and stdout, the scripted mock Provider on loopback (`tools/mock-provider/README.md`), no sign-in and nothing read from the user's home. The cases are `rewind_files` (`user_message_id`, `dry_run`) after a `Write` call, with `dry_run` true and false, with an unknown message id, and with and without `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING`; and `side_question` (`question`) while a Turn is held and while none runs, with the `system/control_request_progress` records around its reply. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each request, then exactly one `control_response` follows, it carries the request's `request_id`, and its members and values equal the recording. A value that names the product or its vendor is Ryuzi's (ADR 0003, ADR 0037). Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `rewind_files` with `dry_run` true, then the reply says whether the rewind can run and no file changes; with `dry_run` false the files go back to their state at that user message. Given an unknown message id, or a run without snapshots, then the reply is the recorded error. Verify: a test at AS1 compares the fixture and reads the files after the run.
- [ ] AC4 Given `side_question`, then the answer is the reply's, the held Turn goes on unchanged, and the `system/control_request_progress` records with the request's `request_id` stand where the recording has them (f01/R38, D31 of its spec). Verify: a test at AS1 compares the fixture.
- [ ] AC5 The ledger row of R50 in `ledger.md` cites the new tests as proof and loses the two requests from its gap, `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records, request bodies and files around it.

## Scope

Owns: control/session.
Touches shared: none.
Out of scope: the requests of tickets 65 and 66, and the effect of each request, which stays with F05 (side question) and F06 (rewind).

## Open questions

- This ticket waits for f05-turns-and-streaming/15, f06-sessions-and-history/13 and f08-actions-and-tools/18, whose work the two requests call.
