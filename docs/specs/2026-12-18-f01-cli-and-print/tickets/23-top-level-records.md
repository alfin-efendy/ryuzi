---
id: f01-cli-and-print/23
type: story
title: "Print writes the prompt suggestion, summary and host records"
status: ready-for-agent
blocked_by: []
covers: [R43, R44]
areas: [stream/top-level-records]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: Print writes the prompt suggestion, summary and host records

## Outcome

A print run in stream-json writes a `tool_use_summary` record after a batch of tool calls when `RYUZI_EMIT_TOOL_USE_SUMMARIES` is set, as the reference does with `CLAUDE_CODE_EMIT_TOOL_USE_SUMMARIES`. The ledger rows of R43 and R44 name the other four records and the ticket that writes each of them, or the reason nobody writes it. Demo path: run a Turn with two tool calls and the variable set, and read the record on stdout.

## Why

No fixture records these records, and Ryuzi writes none. Spec: f01-cli-and-print R43, R44. Reading the reference and the other ticket sets shows who builds what.

- `tool_use_summary`: written when the gate `emitToolUseSummaries` is on, which is the environment variable `CLAUDE_CODE_EMIT_TOOL_USE_SUMMARIES` (chunk-7pst6nva.js offset 269518). After a batch of tool calls of the main conversation, the reference asks a small Model for a one-line summary and writes `{type, summary, preceding_tool_use_ids}` (chunk-7pst6nva.js offset 418317, `Hmd` in chunk-apeq4vjx.js offset 6355748, the key names in chunk-zm3v3y1y.js offset 23764). By ADR 0004 the variable is `RYUZI_EMIT_TOOL_USE_SUMMARIES` in Ryuzi. A recording sets the comparator's name, and a Ryuzi test sets Ryuzi's.
- The request that makes the summary goes to the helper Model of the Active Model's Provider (ADR 0007), resolved as ADR 0036 and ADR 0042 resolve it, and to the Active Model when no helper Model is configured. By ADR 0025 and ADR 0079 the words of the request are Ryuzi's own, worded for the Provider. The functional part is the same: one request that carries the batch's tool names, inputs and results and the last assistant text. The record is compared in full, and the request by the facts it carries.
- `prompt_suggestion`: `f05-turns-and-streaming/27` builds the option, the suggestion request and the record in print mode, and leaves only the record's shape to this row.
- `auth_status`: `f04-provider-access-and-models/12` builds the option `--enable-auth-status` and writes the record.
- `transcript_mirror`: `f06-sessions-and-history/18` builds `--session-mirror` and writes the record.
- `update_environment_variables`: the reference does not write it. A host writes it to the reference's stdin, and the reference reads it there (chunk-f1f52pf1.js offset 40440; the writers are the runner and the bridge, chunk-c5fsrrt5.js offset 306586 and chunk-kyar39ng.js offset 55720). Its reading belongs to the control protocol of F11.

## Interfaces

Consumes (exists at this ticket's base):
- The print record writer in `apps/cli/src/adapters/input/print/records.rs` (existing).
- The helper Model's resolver and its requests to the Active Model's Provider (existing, ADR 0036, ADR 0042).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run through the probe harness, when a print run with `--output-format stream-json --verbose` has a Turn with two tool calls in one batch and a final text reply, with `CLAUDE_CODE_EMIT_TOOL_USE_SUMMARIES` set and without it, then the stdout records and the requests the mock Provider received are recorded in a new fixture under `tests/fixtures/print/`. Verify: manual: the fixture exists and `make docs-check` accepts it, and the pull request names the cases and the reference build.
- [ ] AC2 Given the recording with the variable, when the same run runs in Ryuzi with `RYUZI_EMIT_TOOL_USE_SUMMARIES` set, then stdout holds a `tool_use_summary` record equal in keys, order and position to the recorded one, whose `preceding_tool_use_ids` are the ids of the batch and whose `summary` is the text that the mock answered to the helper request. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given the same run, then the mock Provider receives the recorded number of extra requests, each addressed to the helper Model and carrying the batch's tool names, inputs and results and the last assistant text, without the comparator's wording. Verify: the same test compares the facts of each request, not its text.
- [ ] AC4 Given the same run without the variable, then stdout holds no `tool_use_summary` record and the mock Provider receives no extra request, as recorded. Verify: the same test, second case.
- [ ] AC5 The ledger rows of R43 and R44 in `ledger.md` name the new test as proof. Their gaps name `prompt_suggestion` (written by `f05-turns-and-streaming/27`), `auth_status` (`f04-provider-access-and-models/12`), `transcript_mirror` (`f06-sessions-and-history/18`) and `update_environment_variables` (not written by the reference). Verify: `make docs-check` prints no failure for the family folder's ledger, and the rows' text names each record.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: stream/top-level-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: the control protocol (F11) and the features that cause the other four records, each owned by the ticket named above.

## Hints (may be stale)

The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files. The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`: the mock answers a request that is not the main Model's with the fixed text `ok`, so the recorded `summary` is `ok`. The existing stream-json tests are in `apps/cli/tests/stream_json.rs`.

## Open questions

None.
