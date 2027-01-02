---
title: "F05 Turns and streaming: the Turn lifecycle, streamed replies, interruption, retries and errors, thinking, the fallback Model and Turn limits"
spec_id: f05-turns-and-streaming
status: approved
size: standard
created: 2026-12-18
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:7700b8e81699c119fef220ba6d3615d91e9ec55081a8e45cf277faa383a76efd"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F05 Turns and streaming: the Turn lifecycle, streamed replies, interruption, retries and errors, thinking, the fallback Model and Turn limits

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F05: how a Turn starts, streams, ends, is interrupted, is retried or fails; the thinking a request asks for and how it is shown; the fallback Model; and the limits and budgets of a Turn. Each capability is one requirement row with its reference evidence and its scope. The state of each row and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As a user, I can see a Turn in progress and know whether it completed, failed or was interrupted." Its distinguishing observation: "Stop a stream between two chunks. Exactly one terminal outcome, no late output in the next Turn, no implicit reroute or duplicate chargeable retry. Expose unsupported options rather than claiming they took effect."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic".

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids and paths of the verbatim register parts.

## Goals, non-goals, anti-goals

- Goal: every F05 item the extraction method of the root spec returns is owned by one row here.
- Goal: a user or a script author can tell from the ledger which Turn outcomes, retries, interrupts and limits Ryuzi matches today.
- Non-goal: closing a gap or measuring the reference again. Rows without a measurement stay `unmeasured`.
- Non-goal: the shape of a stream-json record. F01 owns every record shape (f01/R20 to f01/R44); a row here owns the behaviour that makes the record and cites F01.
- Anti-goal: a retry, a fallback or a reroute the user did not ask for. Every retry goes to the same destination, and a Turn has exactly one terminal outcome.

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | A print Turn streams the Provider's reply and writes it when the reply completes: the text and LF in text mode, the result object in json, and in stream-json each content block's `assistant` record after its block stops, then one result. | chunk-apeq4vjx.js: "case"content_block_stop":if(o.index===e.openTextIndex)e.openTextIndex=void 0;return;"; research/register.md, the `-p … --output-format stream-json --verbose` row | in |
| **R2** | An interactive Turn draws nothing of a text block before the block stops; meanwhile the spinner row shows the elapsed seconds and the streamed token estimate, and at the message's stop a completion row replaces the spinner row, which names the time the Turn worked, leaving out time spent at a permission prompt, and which the `showTurnDuration` setting can turn off. | chunk-w5hzhzjk.js: "Show "Cooked for Nm Ns" after each assistant turn"; research/register.md, "The Turn's spinner row, timer, tip row and stream order" | in |
| **R3** | A thinking block adds ` · thinking` to the spinner row, is shown as `Thinking for Ns…` with its text and collapses to `Thought for Ns` when the text block stops; the next request carries the thinking block with its signature as streamed. | chunk-d6s07s7y.js: "let wb=M?"Thinking":"Thought""; research/register.md, the thinking and tool-use blocks row | in |
| **R4** | `--thinking`, `--max-thinking-tokens`, the `alwaysThinkingEnabled` setting and the thinking variables choose whether a request asks for thinking, adaptive or with a token budget, and whether interleaved thinking and `ultrathink` apply. | chunk-ht86dyvc.js: "new wi("--thinking <mode>","Thinking mode: enabled (equivalent to adaptive), disabled")"; chunk-apeq4vjx.js: "{type:"enabled",budget_tokens:Math.min(Ke,U-1)}" | Withdrawn (2026-12-18: listed once, under f04/R38, by product-parity R6) |
| **R5** | `--thinking-display`, the `showThinkingSummaries` setting and `CLAUDE_CODE_THINKING_DISPLAY_UPDATES` choose how thinking content appears in the response and in the transcript. | chunk-ht86dyvc.js: "new wi("--thinking-display <display>","How thinking content appears in the response")" | in |
| **R6** | A reply's tool-use block streams its input, the Turn runs the tool after the reply ends, and the Turn goes on with the tool result in a new request until a reply asks for no tool; `CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING` sets how tool input streams. | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING:()=>"; research/register.md, the thinking and tool-use blocks row | in |
| **R7** | A first reply that ends normally with no visible text (no content block, a whitespace-only text block or a thinking block only) gets one follow-up request in the same Turn, with the reference's text, and the follow-up's reply is the Turn's reply. | chunk-612xhxs5.js: "[Your previous response had no visible output. Please continue and produce"; research/register.md, "A reply with no content block" | in |
| **R8** | A reply stopped at the output limit is followed up with the reference's output-limit reminder, a reply with text or a cut call up to three times in a Turn, and `CLAUDE_CODE_MAX_OUTPUT_TOKENS` sets the request's output limit and the message that names it. | chunk-612xhxs5.js: "Output token limit hit. Resume directly"; chunk-apeq4vjx.js: "output token maximum. To configure this behavior, set the CLAUDE_CODE_MAX_OUTPUT"; chunk-7pst6nva.js: "{maxOutputTokensRecoveryCount:0,serverErrorCutRetryCount:0" | in |
| **R9** | A stream that ends around `message_delta`, or is cut after a block has stopped, ends the Turn as recorded: complete when every block is closed, continued by a new streaming request after a cut at `content_block_stop`, and shown interactively as `Connection lost mid-response. The response above may be incomplete.` | chunk-apeq4vjx.js: "Connection lost mid-response. The response above may be incomplete."; research/register.md, "Stream endings around `message_delta`" | in |
| **R10** | A stream cut after the response has started (after `message_start` or a text delta) ends the Turn once, with no automatic re-send and no duplicate charge. | chunk-apeq4vjx.js: "Stream idle timeout - partial response received"; research/register.md, the connection dropped mid-stream row | in; Deviates: ADR 0009 |
| **R11** | After repeated stream cuts, or a reset before `message_stop` with a block still open, the request is sent once more without streaming to the same destination; `CLAUDE_CODE_DISABLE_NONSTREAMING_FALLBACK` turns this off and `CLAUDE_CODE_NONSTREAMING_TIMEOUT_RETRIES` bounds it. | chunk-7pst6nva.js: "Retrying without streaming."; research/register.md, "The non-streaming fallback succeeds, print" | in |
| **R12** | A stream with a damaged frame inside an open content block fails the request instead of running a tool on incomplete input, unless `CLAUDE_CODE_DISABLE_STREAM_DAMAGE_CHECK` turns the check off. | chunk-apeq4vjx.js: "Stream failed as damaged" | in |
| **R13** | A main request whose stream writes no event for 45 s shows `Waiting for API response · will retry in …`, and after the idle limit the client closes the stream and retries; on another server than the Provider's own the first response is waited for 5 minutes; the idle, first-byte and watchdog variables set these limits. | chunk-d6s07s7y.js: "message:"Waiting for API response""; chunk-apeq4vjx.js: "Stream idle timeout - no chunks received"; changelog 2.1.347: "the wait for a first response on custom base URLs, gateways, Bedrock, Vertex and Foundry" | in |
| **R14** | `API_TIMEOUT_MS` sets the request timeout, and a request that times out fails with `Request timed out`. | chunk-apeq4vjx.js: "ion="Request timed out"" | in |
| **R15** | Ctrl+C during a print Turn's held stream closes the connection and ends the Turn as interrupted: `Execution error` with no LF in text mode, an aborted partial `assistant` record, the interruption `user` record and `result/error_during_execution` in stream-json, exit 0; Ctrl+Break exits 0 with no final record. | chunk-jweyq8hm.js: "s="Execution error";break}"; research/register.md, the console interrupt during a held stream row | in |
| **R16** | Ctrl+C in print mode before the first event, during a retry wait or during a tool call ends the Turn as interrupted with the recorded records, cancels the pending retry and sends no further request. | chunk-612xhxs5.js: "API Error: Request was aborted."; research/register.md, the interrupt rows before the first event, during a retry wait and during a tool call | in |
| **R17** | Esc during an interactive Turn's stream commits the partial reply with the row `Interrupted · What should … do instead?`, closes the stream so that no late delta arrives, keeps the composer's draft, and nothing that waits, such as a queued prompt or a background report, starts the stopped work again. | chunk-d6s07s7y.js: "function zd(){return"What should Claude do instead?"}"; changelog 2.1.353: "a background task's report or an active `/goal` restarting work you had stopped"; research/register.md, the Esc, late delta, second prompt row | in |
| **R18** | Esc before the first delta, or during a retry wait, withdraws the Turn: the prompt row leaves the transcript, no interruption row is drawn, the prompt returns to the composer as a draft, and resubmitting sends a byte-identical request. | chunk-d6s07s7y.js: "function zd(){return"What should Claude do instead?"}"; research/register.md, the interrupt before the first event and during a retry wait rows | in |
| **R19** | Esc while a tool runs ends the tool's process tree, marks the call as having no result with the interruption row, sends no request, and the next request carries the tool use with an error result, which says of a call that had started that it may have run in part or in full. | chunk-d6s07s7y.js: "function zd(){return"What should Claude do instead?"}"; strings 2.1.358: "this call was stopped while running, not refused before it ran"; research/register.md, the interrupt during a tool call row | in |
| **R20** | A prompt submitted while a Turn runs or waits to retry is queued under the running prompt, runs after it (joined with the other queued prompts into one user message), can be moved back to the composer with Up, and can be sent at once. | chunk-7efwbsvy.js: "Press up to edit queued messages"; chunk-612xhxs5.js: "The user sent a new message while you were working:" | in |
| **R21** | `/btw [question]` asks a side question while a Turn runs, without interrupting it, and its panel copies the answer, goes on with it in a fork, clears and browses the side questions. | chunk-apeq4vjx.js: "type:"local-jsx",name:"btw",description:"Ask a side question without interrupting Claude""; changelog 2.1.346: "Fixed forking a `/btw` side question with `f` asking the question a second time" | in |
| **R22** | A failure before response content (429, 5xx, 529, 401, a refused, closed or reset connection) is retried to the same destination with a byte-identical request, waiting min(500·2^(n−1), 32000) ms plus 0–25 %, up to 10 retries, then ends the Turn with the recorded message and exit 1. | chunk-ct0ywn12.js: "retry_delay_ms:T().int(),error_status:T().int().nullable()"; research/register.md, the 529/500 before streaming row | in |
| **R23** | The `retry-after` and `x-should-retry` headers change the wait or end the Turn as recorded: a longer `retry-after` lengthens the wait, one above 60 s or an HTTP-date is handled as recorded, and `x-should-retry: false` ends the Turn after one request. | chunk-00e0r7x5.js: "e.headers?.get?.("x-should-retry")!=="false""; chunk-00e0r7x5.js: "retryAfter:e.headers?.get?.("retry-after")" | in |
| **R24** | A third consecutive 529 on the main request ends the Turn with `API Error: Repeated 529 Overloaded errors. …` and exit 1, where the reference applies that rule. | chunk-apeq4vjx.js: "$Ke="Repeated 529 Overloaded errors""; research/register.md, the print retry notice row | in |
| **R25** | While an interactive Turn waits to retry, the spinner row becomes `API error · retrying in Ns · attempt k/10` and counts down, the label turns to the formatted error from the attempt the reference names, and the composer keeps focus and any draft. | chunk-d6s07s7y.js: "retrying in ${W}${Z}"; research/register.md, the interactive retry before streaming row | in |
| **R26** | In print mode a retry wait that ends 5 s or more into the Turn is announced once on a terminal stderr (`… · retrying in Ns · attempt k of 10`), and nothing is written to a piped stderr. | chunk-jweyq8hm.js: "retrying in ${Mn(Math.ceil(e.retry_delay_ms/1000)*1000)}"; research/register.md, the print retry notice row | in |
| **R27** | A 429 with the `anthropic-ratelimit-unified-*` headers changes the interactive retry label to the limit and its reset time (`5-hour limit reached`, `Weekly limit reached`) and changes nothing in print mode. | chunk-1b4j8rqh.js: "anthropic-ratelimit-unified-representative-claim"; research/register.md, the `anthropic-ratelimit-unified-*` rows | in |
| **R28** | A Turn that ends on an error shows the reference's error message (`API Error: …`, `Invalid API key · Fix external API key`, `Please run /login`) in place of the completion row, the empty composer shows the placeholder of the error's class, and a refusal that is not about the sign-in does not tell the user to sign in. | chunk-1b4j8rqh.js: "var gf="API Error""; chunk-7efwbsvy.js: "try_again:"Resend your message to try again""; strings 2.1.358: "Once fixed, send a message"; changelog 2.1.346: "telling you to run `/login` when the API refuses a request for another reason" | in |
| **R29** | A request that the Provider refuses is sent again as the reference resends it before the Turn ends with the refusal's message: after a 400 or a 422 without optional features, which stay off until `/clear` once such a resend is accepted, and without earlier thinking where the reference drops it; after a 403 or a 400 that names a beta header or an optional member without it, which then stays off; and after a refusal of pictures without them, to the same Model; `CLAUDE_CODE_DISABLE_REPLAYED_THINKING_PROBE` turns the resend without thinking off. | chunk-7efwbsvy.js: "var kRe="Once fixed, resend your message""; changelog 2.1.347: "Claude Code retries once, then turns off optional API features until `/clear`"; changelog 2.1.354: "it now answers without images instead of using `--fallback-model`"; research/register.md, "Persistent and recovered 400 responses in text and JSON" | in |
| **R30** | `CLAUDE_CODE_MAX_RETRIES` and the overload retry variables set the number of retries and the waits, as the reference clamps and applies them. | chunk-apeq4vjx.js: "clamped to"; research/register.md, "Retry-after 61 on a 529 with the delay cap raised" | in |
| **R31** | The retry watchdog variables keep an unattended Turn waiting through usage and model limits up to their maximum waits. | chunk-apeq4vjx.js: "function FR(){return r.CLAUDE_CODE_RETRY_WATCHDOG" | in |
| **R32** | A failed Turn's result names its cause and timing as recorded: `is_error`, `terminal_reason`, `api_error`, `api_error_status`, the synthetic `assistant` message, `duration_api_ms` and `time_to_request_ms`, including a prompt refused for want of a credential. | chunk-ct0ywn12.js: "terminal_reason:ge().optional(),begun_message_ids"; research/register.md, "Failures in json and stream-json, print" | in |
| **R33** | A Turn's usage and cost add up every request of the Turn (cut attempts and follow-ups included), keep the reply's usage object as sent, and name the Model that answered in `modelUsage`. | chunk-6rxf49x5.js: "modelUsage:Te(n(),u({costUSD:T(),costBasis:n().optional()})).optional()"; research/register.md, "Usage results in json and stream-json, print" | in |
| **R34** | Each main request carries the whole conversation so far, including an interrupted Turn's partial text and the `[Request interrupted by user]` marker. | chunk-apeq4vjx.js: "\[Request interrupted by user[^\]]*\]"; research/register.md, "Three prompts in one session" | in |
| **R35** | During a Turn of silent tool calls the reference adds its silent-turn reminder after the recorded number of replies, as the silent-turn variables set it. | chunk-apeq4vjx.js: "FE("silent_turn_reminder",o,e,r.CLAUDE_CODE_SILENT_TURN_REMINDER)"; research/register.md, "Print JSON with silent Read, Glob, batch and progress calls" | in |
| **R36** | `--fallback-model` and the `fallbackModel` setting name a list of Models in order, and send the Turn to the next one after the third consecutive overload, or when a Model is not found, denied, blocked or fails with an error that is not retried, with no notice in text mode, try the main Model again at the start of each Turn, and take a list that names only the main Model as no fallback, without an error (D18); the fallback variables change when it applies. | chunk-ht86dyvc.js: ".option("--fallback-model <model>""; chunk-ht86dyvc.js: "when the main model is busy or unavailable (comma-separated, in order)"; chunk-7pst6nva.js: "Switched to ${s} due to high demand for ${o}" | in |
| **R37** | A refused reply is retried, or sent to a fallback Model, as the reference does, unless the refusal variables turn it off. | chunk-7pst6nva.js: "subtype:"model_refusal_fallback"" | in |
| **R38** | `--max-turns` and `CLAUDE_CODE_MAX_TURNS` end a print run after that many Turns with `Error: Reached max turns (N)`, or `error_max_turns` in json and stream-json, and exit 1. | chunk-ht86dyvc.js: "new wi("--max-turns <turns>","Stop after this many turns (only works with --print)")"; chunk-jweyq8hm.js: "Error: Reached max turns (${this.limits.maxTurns})" | in |
| **R39** | `--max-budget-usd` stops a print run once its cost reaches the amount, with `Error: Exceeded USD budget (X)`, or `error_max_budget_usd` in json and stream-json, and exit 1. | chunk-jweyq8hm.js: "Error: Exceeded USD budget (${this.limits.maxBudgetUsd})" | in |
| **R40** | `--task-budget <tokens>` sends the API-side task budget with each request and refuses a value that is not a positive integer. | chunk-apeq4vjx.js: "o.task_budget={type:"tokens",total:"; chunk-ht86dyvc.js: "new wi("--task-budget <tokens>","API-side task budget in tokens (output_config.task_budget)")" | in |
| **R41** | Requests mark the conversation for prompt caching as the reference does, with the cache lifetime that `promptCacheTtl` and the prompt-caching variables choose, and no marks when a variable turns caching off. | chunk-w5hzhzjk.js: "Prompt cache TTL for the main conversation"; research/register.md, "Print JSON with silent Read, Glob, batch and progress calls" | Withdrawn (2026-12-18: listed once, under f07/R28, f07/R29 and f07/R30, by product-parity R6) |
| **R42** | `--prompt-suggestions`, the `promptSuggestionEnabled` setting and `CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION` turn on a predicted next prompt after each Turn. | chunk-ht86dyvc.js: "new wi("--prompt-suggestions [value]","Turn on prompt suggestions." | in |
| **R43** | `/goal` with a condition sets a goal (and `/goal clear` removes it) that is checked before a Turn stops, keeps a limit in the condition exactly, and does not go along with a fork, and the `modelProposedGoals` setting and `CLAUDE_CODE_GOAL_CHECKIN_MINUTES` govern the goals the Model proposes and the check-ins. | chunk-j4tysghb.js: "type:"local-jsx",name:"goal",description:"Set a goal Claude checks before stopping""; changelog 2.1.354: "when only a limit such as "or stop after 20 turns" ended the goal" | in |
| **R44** | `CLAUDE_CODE_STALL_TIMEOUT_MS_FOR_TESTING`, a timing knob of the reference's own tests. | chunk-gw03y702.js: "CLAUDE_CODE_STALL_TIMEOUT_MS_FOR_TESTING:()=>" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R45** | Internal switches of the Turn loop that change no behaviour a user or a script can observe: held-message recognition and stops, reply holds, the result nonce, nested user repair, mid-conversation system text, internal streamed formats and the first call's thinking titles. | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_HELD_MESSAGE_RECOGNITION:()=>eN" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |

Acceptance examples:

- R1: Given `-p --output-format stream-json --verbose` and a reply of one text block in two deltas, when the run ends, then stdout holds `system/init`, one `assistant` record with the whole block and `result/success`, as `tests/fixtures/print/stream-json-two-deltas.json` records, and the exit status is 0.
- R15: Given a print Turn whose stream is held after one text delta, when Ctrl+C arrives, then text mode prints `Execution error` with no LF and exits 0, as `tests/fixtures/print/interrupt-held-stream.json` records.
- R17: Given an interactive Turn streaming `Alpha`, when Esc is pressed, then `● Alpha` and the interruption row are committed, the late delta writes nothing, and the next request carries the partial text and `[Request interrupted by user]`.
- R22: Given two 529 answers and then a reply, when a print run sends its prompt, then three byte-identical requests go to the same destination with waits of 500–625 ms and 1000–1250 ms, and the exit status is 0.
- R24: Given three consecutive 529 answers and no fallback Model, when a print run sends its prompt, then stdout holds the repeated-529 message, three requests were sent and the exit status is 1.
- R36: Given `--fallback-model` naming another Model and three 529 answers, when the run sends its prompt, then the fourth request is built for the fallback Model and is sent within 10–13 ms, text mode says nothing of the switch, and the exit status is 0.
- R38: Given `--max-turns 1` and a reply that asks for a tool, when the run ends, then the tool's result is recorded, no second request is sent, stdout is `Error: Reached max turns (1)` with no LF and the exit status is 1.

Notes on the rows:

- The record shapes these rows produce belong to F01: `system/api_retry` (f01/R29), `system/thinking_tokens` (f01/R30), `system/model_fallback` and `model_refusal_fallback` (f01/R34), `system/turn_duration` and the other Turn lifecycle records (f01/R36), `stream_event` (f01/R24), `rate_limit_event` (f01/R41), `prompt_suggestion` (f01/R43) and the result's keys (f01/R19, f01/R21).
- The interactive screen's drawing of a reply (Markdown, word wrap, trailing spaces, the scroll hint, the classic renderer, the spinner's verbs, frames and tips) belongs to F02, though some of its fixtures sit in this family's register part.
- `--effort`, the effort cap and `/fast` belong to F04 (Model selection and effort); ADR 0034 decides how the effort cap applies in print mode.
- The Esc and Ctrl+C keys themselves, and the exit window of Ctrl+C twice, belong to F02; the rows here own what an interrupt does to the Turn.
- The session records a follow-up or an interrupt leaves, and the session title request, belong to F06; the task-list and to-do-list tools of the register part belong to F08 and F12.
- Ryuzi writes its own name where the reference's interruption row names Claude (`What should Ryuzi do instead?`); that is the identity substitution of product-parity D1 and D2, not a deviation.
- R10's reference behaviour, one automatic re-send after content has streamed, is the deliberate difference of ADR 0009. So are the retries with waits that the reference makes since 2.1.339 after a server error cut off a reply on two cloud platforms.
- R29 is about members of the Anthropic Messages form. Each resend drops what Ryuzi's own request holds of what the reference drops, in the reference's order, and a step that would drop nothing is not sent (D17). The requests of OpenAI and Antigravity hold none of these members, so they are sent once.
- The recordings of 2.1.337 were made with telemetry off. Where the changelog names a fault that shows only then (R17, R25), the behaviour is measured again on 2.1.358 (product-parity D50).

## Current state

The survey of 2026-12-17 traced 17 F05 capabilities (notes in the run's research folder of the main checkout, `ref-f04-f05-f06.md` and its detail file): 9 covered, 3 partial, 2 inventoried only and 3 missing. For F05:

- The retry engine of ADR 0009 and ADR 0040 is built (`crates/ryuzi-engine/src/domain/retry.rs`), with the waits, the 10 retries, the 401 count, `retry-after`, `x-should-retry`, the interactive retry row and the print notice, pinned by `apps/cli/tests/stream_json.rs` and `apps/cli/tests/terminal_retry.rs`.
- Print interrupts, interactive Esc, queued prompts, `--max-turns`, `--max-budget-usd`, `--fallback-model` and the no-visible-output follow-up are built (`apps/cli/tests/print_interrupt.rs`, `apps/cli/tests/print.rs`, `apps/cli/tests/stream_json.rs`).
- Ryuzi always asks for adaptive thinking, lists `--thinking`, `--thinking-display`, `--max-thinking-tokens` and `--task-budget` as hidden options only, accepts the thinking, fallback, suggestion and cache settings without effect, reads none of the retry, timeout, thinking or caching variables, draws no stall row, and lists `/btw` and `/goal` without an effect.
- Many characterization fixtures of the family are compared by no test; each is named in its ledger row's gap.
- The verbatim register part of this family is [research/register.md](research/register.md), and the interaction contract part is [research/interaction-contract.md](research/interaction-contract.md).

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- The backoff rule: min(500·2^(n−1), 32000) ms plus 0–25 %, at most 10 retries (`tests/fixtures/print/retry-before-stream.json`, ADR 0009).
- Every retry and every fallback request goes to the Turn's destination or to the fallback Model the user named; nothing reroutes to another Provider (ADR 0001, ADR 0009).

## Approaches considered

1. **One row per observable behaviour of a Turn, with the variables grouped by the behaviour they tune (chosen).** 56 environment variables share 18 rows, and R44 withdraws the 57th; each group can be delivered and ticketed as one piece, and the surface list still names every variable.
2. One row per fixture of the register part. Rejected: about 110 rows, many of which measure the same behaviour on another screen size or output format, and several of which belong to F02 or F06.
3. Leaving the retry and timeout variables to F09 as settings. Rejected: a variable belongs to the family whose behaviour it changes (product-parity, "Ownership in practice").

## Design

### Ownership in this family

- F05's options are the root options whose effect is a Turn's thinking, its fallback Model, its limits and budgets or its suggestions: `--fallback-model`, `--max-turns`, `--max-budget-usd`, `--task-budget`, `--thinking`, `--thinking-display`, `--max-thinking-tokens` and `--prompt-suggestions`.
- Thinking (whether a request asks for it and how it is shown) is F05's, because F05's subjects name the thinking display and F04's name effort only (D2).
- Prompt suggestions and `/goal` are F05's, because both act at the end of a Turn (D5, D6).
- `showTurnDuration` is F05's, because it decides whether a Turn's completion row (R2) is drawn (D12).
- Prompt caching is F05's, because its markers and lifetime are part of each request a Turn sends (D7).
- The silent-turn reminder is F05's, because it is inserted during a Turn by the Turn's length (D8).
- Every message subtype and top-level record is F01's (F01 D1); the control subtypes, `interrupt` among them, are F11's.
- The keybinding actions that interrupt or queue (`chat:cancel` and the others) are F02's, because keybindings are F02's subject and F02 comes first.

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F05 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- A Turn has exactly one terminal outcome: completed, failed or interrupted. An interrupted or failed Turn writes no late output into the next Turn (R15 to R19).
- An option that Ryuzi parses but does not implement is refused with `ryuzi: unsupported invocation` and exit 1 until its row is delivered, so that no unsupported option is reported as applied. The reference accepts it; the ledger row states the gap.
- A retry never changes the request's bytes, except where the reference changes them (the resend of a refused request, R29; the request that goes on from a reply that the output limit cut, R8; the request without streaming, R11; the request for the fallback Model, R36).
- A fixture that records a case no Ryuzi test compares leaves its row `partial` or `measured`, with the fixture named in the gap.

## Testing decisions

- Print rows are observed at AS1 of the root spec: the executable with argv, pipes, a fresh profile and the mock Provider, through stdout and stderr bytes, the exit status and the requests the mock received.
- Interactive rows (R2, R3, R17 to R20, R25, R27, R28) are observed at AS2 on conhost (ADR 0001), against the terminal fixtures under `tests/fixtures/terminal/`.
- Retry timing is compared by the backoff rule's ranges, not by exact milliseconds.
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 29 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 29.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | The rows are grouped by observable behaviour; each variable joins the row of the behaviour it tunes | grouped; one row per variable | grouped | agent's call |
| D2 | `--thinking`, `--max-thinking-tokens`, `--thinking-display`, `alwaysThinkingEnabled`, `showThinkingSummaries` and the thinking variables belong to F05, because F05's subjects name the thinking display and F04's name effort, not thinking | F05; F04 | F05 | agent's call |
| D3 | R10 carries `Deviates: ADR 0009`, because Ryuzi does not re-send after content has streamed | mark it; leave `in` | mark it | agent's call |
| D4 | The env-var items of F05 are the names of the two env-var searches whose names point to retries, timeouts, stream watchdogs, thinking, the output limit, fallback, refusal, Turn limits, prompt caching, suggestions, goals or the silent-turn reminder, read one by one; the other names are left to their families | this filter; every name read one by one | this filter | agent's call |
| D5 | `--prompt-suggestions`, `promptSuggestionEnabled` and its variable belong to F05, because a suggestion is made after a Turn ends; the composer that shows it is F02's | F05; F02 | F05 | agent's call |
| D6 | `/goal`, `modelProposedGoals` and `CLAUDE_CODE_GOAL_CHECKIN_MINUTES` belong to F05, because a goal decides whether a Turn stops; `/btw` belongs to F05, because it asks during a running Turn | F05; F03 | F05 | agent's call |
| D7 | `promptCacheTtl` and the prompt-caching variables belong to F05, because they shape every request of a Turn; `subagentPromptCacheTtl` and `CLAUDE_CODE_SUBAGENT_PROMPT_CACHE_TTL` stay with F12 | F05; F07 | F05 | agent's call |
| D8 | The silent-turn reminder (R35) belongs to F05, because a Turn's length triggers it; the reminder text is context and its content may be cited by F07 | F05; F07 | F05 | agent's call |
| D9 | `CLAUDE_CODE_STALL_TIMEOUT_MS_FOR_TESTING` is withdrawn as not applicable (product-parity/D23): it serves the reference's own tests | withdrawn; in | withdrawn | agent's call |
| D10 | The retry watchdog (R31) is `in`, not deferred: it serves unattended local runs and needs no host | in; deferred: server and web-app phase | in | agent's call |
| D11 | The reply-drawing fixtures of the register part (Markdown, wrap, trailing spaces, scroll hint, classic renderer) are F02's subject and get no row here | F02; F05 | F02 | agent's call |
| D12 | `showTurnDuration` belongs to F05 (R2), because a setting key belongs to the family whose behaviour it changes and the key decides whether a Turn's completion row is drawn | F05; F02 | F05 | agent's call |
| D13 | R13, R17, R19, R28, R29 and R43 follow what the changelog and the strings say up to 2.1.358 (product-parity/D50). Each is measured on that version by its ticket before it is built | change the rows; new rows | change the rows | agent's call |
| D14 | R8, R21 and R36 name behaviour of 2.1.337 that the rows left out: the continuation of a long answer, the keys of the side question's panel, and the list of fallback Models with its further reasons | change the rows; new rows | change the rows | agent's call |
| D15 | The resends after a 403 that names a beta header and after a 422, which a recording holds and no row named, belong to R29 with those after a 400 | R29; a row of their own | R29 | agent's call |
| D16 | `--task-budget` is refused for a Provider whose API has no such member, and a prompt suggestion without a configured helper Model is asked of the Turn's own Model (R40, R42) | refuse and ask the Turn's Model; ignore the option and send nothing | refuse and ask the Turn's Model | agent's call |
| D17 | The resends of R29 follow the reference's order, measured on 2.1.358, and drop only what Ryuzi's own request holds. That holds for every Provider whose request has the Anthropic Messages form, and for no other (product-parity/D3, ADR 0106) | drop what the request holds; copy the reference's requests one by one; send nothing again | drop what the request holds | agent's call, 2027-01-01 |
| D18 | A fallback equal to the main Model is accepted and has no effect (R36), as 2.1.358 does it: `tests/fixtures/print/fallback-model-list.json`, case `list-main-only`. The row had said that it is refused | follow the reference; refuse it | follow the reference | owner ruling (2027-01-02) |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 29).

## Out of scope

- The shapes of the records a Turn writes: F01.
- Effort, the effort cap, fast mode and Model selection: F04.
- Drawing a reply on the screen, the spinner's look and the keys: F02.
- The tools a Turn runs and their permission prompts: F08. Sub-agents and background work: F12.
- Session records, resume and titles: F06.

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md); interaction contract part: [research/interaction-contract.md](research/interaction-contract.md)
- ADRs: [0001](../../adr/0001-parity-contract.md), [0009](../../adr/0009-retry-only-before-response-content.md), [0034](../../adr/0034-apply-fallback-model-and-effort-cap-without-a-notice.md), [0039](../../adr/0039-follow-up-a-reply-with-no-content-block.md), [0040](../../adr/0040-build-the-retry-engine-in-p10.md), [0106](../../adr/0106-offer-a-feature-for-every-provider-where-the-reference-leaves-some-out.md)
