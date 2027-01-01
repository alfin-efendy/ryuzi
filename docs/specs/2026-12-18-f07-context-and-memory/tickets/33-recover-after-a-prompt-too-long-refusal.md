---
id: f07-context-and-memory/33
type: story
title: "A Turn recovers when the Provider refuses an oversized prompt"
status: ready-for-agent
blocked_by: [24]
covers: [R37]
areas: [compaction/refusal]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: A Turn recovers when the Provider refuses an oversized prompt

## Outcome

The Session makes room for a refused prompt and retries it once. Demo path: complete one Turn, have the mock Provider refuse the next prompt with HTTP 400 and watch the reply arrive without resubmission.

## Why

The driver checks context size before sending. A refusal below the local threshold still ends the Turn. Spec: [f07-context-and-memory R37](../spec.md#requirements), with result and boundary records under [f01/R21 and f01/R35](../../2026-12-18-f01-cli-and-print/spec.md#requirements).

## Interfaces

Consumes (exists at this ticket's base):
- Automatic compaction, its settings and summary request (from 24).
- The driver's Provider error, Session journal and stream records (existing).
Produces:
- One automatic boundary and a retry of the pending prompt, or a terminal refusal.

## Acceptance criteria

- [ ] AC1 A main request refused with HTTP 400 and `invalid_request_error` enters recovery for a message beginning `prompt is too long` regardless of case, or the equivalent `error.details.error_code` of `prompt_too_long`. Verify: test both forms and ordinary 400, other error kinds and other statuses at the Provider adapter.
- [ ] AC2 With completed history and automatic compaction enabled, the mock sees `One.`, refused `Two.`, two summary requests for the recorded untagged replies, then one retry of `Two.`. The second summary request asks for tags. These two requests are recorded again on 2.1.358 as tests/fixtures/context/auto-compact-too-long-summaries.json, because since 2.1.341 the reference writes "the summary directly, without a draft first", and Ryuzi sends as many as that recording shows. The retry uses the first summary between attribution and `Two.`, followed by the fresh environment. It omits the old prompt and reply. Verify: compare the two main requests and the retry with `auto-compact-too-long-120x40.json`, and the summary requests between them with the new fixture.
- [ ] AC3 The shell shows `Two.` and `Reply two.` once with no settled refusal. The journal has one `compact_boundary` with trigger `auto` and one transcript-only summary. Verify: compare the recorded rows and journal after exit. Inject a failed summary and a second refusal separately to check that neither loops or repeats an Action.
- [ ] AC4 On the first print exchange the same refusal sends no summary or retry. The synthetic assistant reports `invalid_request` and the result has `subtype: success`, `is_error: true`, `terminal_reason: prompt_too_long` and zero usage. Both explain that a single-exchange conversation cannot be compacted. Verify: compare the three stream records, empty stderr, exit 1 and absent boundary in `auto-compact-too-long-print.json`.
- [ ] AC5 With `DISABLE_AUTO_COMPACT=1` the shell shows `Context limit reached · /compact or /clear to continue`. With `DISABLE_COMPACT=1` it shows `Context limit reached · /clear to continue`. Both show `Once fixed, resend your message` and send no summary or retry. Verify: compare `auto-compact-off-env-120x40.json` and `auto-compact-off-compact-120x40.json`.
- [ ] AC6 R37 gains the refusal tests alongside the existing threshold proof. Verify: run `make docs-index` and `make docs-check` and inspect the ledger.

## Test seam

Bring the four missing recordings above into `tests/fixtures/context/`. They are in `fixtures/context/` of commit `092bb5b4`, which is not in this repository: take them with `git --git-dir` from the bare repository `D:/ryuzi-probes/orchestrator/review-clones.git`. Compare AS1 print and AS2 shell runs against a loopback Provider. Use the recording's message and block order with Ryuzi's own summary prose (ADR 0025).

## Edge cases to pin

Do not compact a second time after a successful compaction in this Turn. An interrupted or failed summary commits no boundary. Retain the original refusal on summary failure and keep the Session's routing and consent checks.

## Scope

Owns: compaction/refusal.
Touches shared: the request loop, Provider error classification and both Clients' error reports.
Out of scope: threshold calculation (39), a conversation that one compaction does not bring below the limit (46), manual command availability (23), and the advance warning (34).

## Hints (may be stale)

Use `79b87bca`, in the same bare repository, for the refusal cases. Follow `driver::Handle` in `crates/ryuzi-engine/src/application/driver.rs` and the summary path in `crates/ryuzi-engine/src/application/chat.rs` (ADR 0063). The existing failed-summary tests exercise a different HTTP 400.

## Open questions

None.
