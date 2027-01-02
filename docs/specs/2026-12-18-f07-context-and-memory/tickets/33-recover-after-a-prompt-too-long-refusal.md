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

- [ ] AC1 A main request that is refused with an error message that holds `prompt is too long` or `input is too long for requested model`, in any case and at any position, enters recovery, and so does the message of case `match-context-length-exceeded`. The status (400, 413, 422, or 500 with retries off) and the error type do not decide. `error.details.error_code` of `prompt_too_long` under another message does not enter recovery (cases `match-*` of tests/fixtures/context/auto-compact-too-long-summaries.json). Verify: test these forms and an ordinary 400 at the Provider adapter.
- [x] AC2 The behaviour of the reference is recorded: tests/fixtures/context/auto-compact-too-long-summaries.json holds both summary requests and the retry, which refusals recover, a failed summary, further refusals, the first exchange, compaction turned off and a refusal after a tool round, in print and in the shell, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC3 The shell shows `Two.` and `Reply two.` once with no settled refusal. The journal has one `compact_boundary` with trigger `auto` and one transcript-only summary. Verify: compare the recorded rows and journal after exit. Inject a failed summary and a second refusal separately to check that neither loops or repeats an Action, and compare the messages of cases `summary-fails`, `second-refusal`, `shell-summary-fails` and `shell-third-refusal`.
- [ ] AC4 On the first print exchange the same refusal sends no summary or retry. The synthetic assistant reports `invalid_request` and the result has `subtype: success`, `is_error: true`, `terminal_reason: prompt_too_long` and zero usage. Both explain that a single-exchange conversation cannot be compacted. Verify: compare the three stream records, empty stderr, exit 1 and absent boundary in `auto-compact-too-long-print.json`.
- [ ] AC5 With `DISABLE_AUTO_COMPACT=1` the shell shows `Context limit reached · /compact or /clear to continue`. With `DISABLE_COMPACT=1` it shows `Context limit reached · /clear to continue`. The composer then shows `Once fixed, send a message` (2.1.337 showed `resend your message`), and neither sends a summary or retry. Verify: compare `auto-compact-off-env-120x40.json` and `auto-compact-off-compact-120x40.json`, with the composer line from cases `shell-off-auto` and `shell-off-compact`.
- [ ] AC6 R37 gains the refusal tests alongside the existing threshold proof. Verify: run `make docs-index` and `make docs-check` and inspect the ledger.
- [ ] AC7 With completed history and automatic compaction enabled, the mock sees `One.`, refused `Two.`, two summary requests for untagged replies, then one retry of `Two.`. The second summary request is the first with a paragraph that asks for tags, and a tagged first reply leaves it out (case `print-tagged`). The retry uses the first summary between attribution and `Two.`, followed by the fresh environment. It omits the old prompt and reply. Verify: compare the two main requests and the retry with `auto-compact-too-long-120x40.json`, and the summary requests between them with cases `print-untagged` and `shell-untagged` of the new fixture.

## Test seam

Bring the four missing recordings above into `tests/fixtures/context/`. They are in `fixtures/context/` of commit `092bb5b4`, which is not in this repository: take them with `git --git-dir` from the bare repository `D:/ryuzi-probes/orchestrator/review-clones.git`. Compare AS1 print and AS2 shell runs against a loopback Provider. Use the recording's message and block order with Ryuzi's own summary prose (ADR 0025).

## Edge cases to pin

Do not compact a second time after a successful compaction in this Turn. An interrupted or failed summary commits no boundary. On summary failure end the Turn with `Prompt is too long · automatic compaction failed: <error of the summary request>` (case `summary-fails`), and keep the Session's routing and consent checks.

- A second refusal ends the Turn with `Prompt is too long · compacted as far as it can go, but the request is still about 210k tokens, over the 200k context limit` (case `second-refusal`). The shell adds `· /rewind to go back · /clear to start fresh` (case `shell-third-refusal`).
- The summary request of a history with one completed Turn starts with the user message `[earlier conversation truncated for compaction retry]` (case `print-untagged`).
- A refusal after a tool round keeps the call and its result in the retry, and the Tool does not run again (case `after-tool-round`).
- The shell ends the failed summary row with `· /clear to start fresh` (case `shell-summary-fails`).

## Scope

Owns: compaction/refusal.
Touches shared: the request loop, Provider error classification and both Clients' error reports.
Out of scope: threshold calculation (39), a conversation that one compaction does not bring below the limit (46), manual command availability (23), and the advance warning (34).

## Hints (may be stale)

Use `79b87bca`, in the same bare repository, for the refusal cases. Follow `driver::Handle` in `crates/ryuzi-engine/src/application/driver.rs` and the summary path in `crates/ryuzi-engine/src/application/chat.rs` (ADR 0063). The existing failed-summary tests exercise a different HTTP 400.

## Open questions

None.
