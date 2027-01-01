---
id: f05-turns-and-streaming/06
type: story
title: "The no-visible-output and output-limit follow-ups match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R7, R8]
areas: [turn/follow-up]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The no-visible-output and output-limit follow-ups match their fixtures

## Outcome

A reply of a whitespace-only block beside visible text gets no follow-up, and a reply with no content block after a tool result gets the one follow-up that the recordings show. A reply with no content block that stops at the output limit gets the recorded reminder, and `RYUZI_MAX_OUTPUT_TOKENS` (the reference's `CLAUDE_CODE_MAX_OUTPUT_TOKENS`, renamed by ADR 0004) sets the output limit and the message that names it. Demo path: run the new tests of the fixtures and see each recorded request pass.

## Why

Four fixtures are compared by no test, and Ryuzi sends a fixed output limit. Spec: f05-turns-and-streaming R7, R8.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/whitespace-block-beside-text.json`, when each of its four variants (`whitespace-block-first-text`, `whitespace-block-first-sj`, `whitespace-block-last-text`, `whitespace-block-last-sj`) runs, then one request is sent and no follow-up. stream-json writes one `assistant` record, for `Hello world.` only. The result is the last text block's text, so with the whitespace block last, text output prints ` \n\t` and LF and stream-json's `result` is ` \n\t`. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/terminal/whitespace-block-beside-text-120x40.json` and `tests/fixtures/terminal/empty-after-tool-reopen-120x40.json`, when each recorded Turn runs, then the frames equal the recordings. For the second fixture this holds for both launches, and the main requests of the first launch (1 to 3, request 3 following the empty reply after the `Read` result) and request 4 of the `--continue` launch carry the history as recorded: request 3 holds the new reminder and request 4 retains both. Verify: a test at the interactive seam compares both fixtures.
- [ ] AC3 Given `tests/fixtures/print/max-tokens-follow-up-lf.json`, when a reply with no content block stops at `max_tokens`, then the follow-up request carries the first user message with one LF appended to its prompt block (`Say hello.` becomes `Say hello.\n`, and `Say hello.\n` from stdin becomes `Say hello.\n\n`), then the appended block `<system-reminder>`, the output-limit reminder and `</system-reminder>`, and every other request field is unchanged. The reminder is compared in two parts, by ADR 0025: word for word up to `Output token limit hit. Resume directly`, and the rest by the four instructions it carries (no apology, no recap, pick up mid-thought where the cut happened, break the remaining work into smaller pieces). stream-json writes the bare follow-up text as a `user` record with `isSynthetic` true, and the exit status is 0. Verify: a test at the executable seam compares the fixture in the fields it records, leaving out the system prompt and the tool descriptions.
- [ ] AC4 The reference's behaviour for `CLAUDE_CODE_MAX_OUTPUT_TOKENS` set to a value below the Model's limit, to a value above it, to an invalid value and unset is recorded as a fixture beside the existing ones: the `max_tokens` of the request, and, for a reply with text that stops at `max_tokens`, the message shown in a streamed request and in one sent without streaming (`chunk-apeq4vjx.js`, function `f1o`). Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used. The recording is made only through the harness whose rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` (print mode or a terminal, on loopback, no sign-in, nothing read from the user's home).
- [ ] AC5 Given each recorded value, then the request's `max_tokens` and the message equal the recording, with `RYUZI_MAX_OUTPUT_TOKENS` named where the recording names `CLAUDE_CODE_MAX_OUTPUT_TOKENS` (ADR 0004) and Ryuzi's name where it names Claude (product-parity D1 and D2). The test sets the variable as `RYUZI_MAX_OUTPUT_TOKENS`, and Ryuzi never reads `CLAUDE_CODE_MAX_OUTPUT_TOKENS`. Verify: a test at the executable seam compares the fixtures.
- [ ] AC6 The ledger rows of R7 and R8 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`. A request is compared in the fields the fixture records. The system prompt and the tool descriptions are Ryuzi's own wording (ADR 0025) and are left out.

## Scope

Owns: turn/follow-up.
Touches shared: the request builder (the output limit).
Out of scope: the continuation of a reply with text or a call that the output limit cut (29): the recording of AC4 holds it, and until 29 lands AC5 compares the message alone; the stop reasons that need no follow-up, the shape of the records (F01), and the shape of the session records that a follow-up leaves (F06), though request 4 of AC2 must carry what they hold.

## Hints (may be stale)

The existing tests are `crates/ryuzi-engine/src/domain/turn.rs::a_first_reply_without_visible_text_is_followed_up_by_its_stop_reason` and `apps/cli/tests/stream_json.rs::a_reply_with_no_visible_output_is_followed_up_once`. The follow-up texts are the constants `NO_VISIBLE_OUTPUT` and `OUTPUT_LIMIT` in `crates/ryuzi-engine/src/domain/turn.rs`.

## Open questions

None.
