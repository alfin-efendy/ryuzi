---
id: f01-cli-and-print/40
type: task
title: "The records that tickets of other families cause are compared in stream-json"
status: draft
blocked_by: []
covers: [R21, R34, R43, R44]
areas: [stream/records-of-other-families]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: The records that tickets of other families cause are compared in stream-json

## Outcome

The records of a refused reply, of a 400 that is sent again, of a deferred call, of a prompt suggestion and of a host's options have the recorded keys in their order, and four rows of the ledger lose their gaps. Demo path: run the named tests and see each fixture pass.

## Why

F01 owns the shape of every record, and other families build what causes them. Each of their tickets proves its own behaviour and leaves the shape to F01 (the scope of f05-turns-and-streaming/23 and 27). Nothing else would compare the keys. Spec: f01-cli-and-print R21, R34, R43, R44.

## Interfaces

Consumes (exists at this ticket's base):
- The resend of a 400 from f05-turns-and-streaming/19, the refusal fallback from f05-turns-and-streaming/23, the prompt suggestion from f05-turns-and-streaming/27, and the deferred call from f10-extensions-and-hooks/53, with the fixtures that these tickets record.
- `--enable-auth-status` from f04-provider-access-and-models/12, `--session-mirror` from f06-sessions-and-history/18, and the answer to `update_environment_variables` from f11-peer-and-control-protocols/02.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the stream-json-400-then-success variant of `tests/fixtures/print/failures-json-and-stream-json.json`, then the test `failed_turns_end_with_the_recorded_result_keys` no longer leaves it out, and its records equal the recording, or the newer one of f05-turns-and-streaming/19 where 2.1.358 sends other requests. Verify: the test runs every variant.
- [ ] AC2 Given the cases of `tests/fixtures/print/stream-json-model-change-records.json` in which a Model refuses, then `model_refusal_fallback` and `model_refusal_no_fallback` have the recorded keys, order and place. Verify: a test at the executable seam compares the fixture. A Model's display name is compared by key and type (ADR 0001).
- [ ] AC3 Given the fixture of f05-turns-and-streaming/27, then the `prompt_suggestion` record has the recorded keys, order and place after the result. Verify: a test at the executable seam compares the whole record.
- [ ] AC4 Given the fixture of f10-extensions-and-hooks/53, then the json and the stream-json result of a deferred call and of a resume whose tool is gone have the recorded keys in order, and every other result has neither `deferred_tool_use` nor a `terminal_reason` of a deferred call. Verify: a test at the executable seam compares both formats.
- [ ] AC5 The ledger rows of R21, R34 and R43 have the state `delivered`, and the row of R44 cites the tests of the three tickets named above for its records and for the line it reads. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS1 of the root spec against the mock Provider. No new recording: each fixture exists or comes with the ticket that builds the behaviour.

## Scope

Owns: stream/records-of-other-families.
Touches shared: none.
Out of scope: the behaviour behind each record.

## Open questions

- Waits for f05-turns-and-streaming/19, 23 and 27, f10-extensions-and-hooks/53, f04-provider-access-and-models/12, f06-sessions-and-history/18 and f11-peer-and-control-protocols/02. The ticket set cannot hold an edge to another spec. This ticket becomes `ready-for-agent` once they are done. Nothing else is open.
