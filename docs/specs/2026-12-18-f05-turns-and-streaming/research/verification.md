# Verification: F05 Turns and streaming

The second agent's check of the draft (docs-restructure-parity-audit R10, AC4 of ticket 11), on 2026-12-18. It read only this folder, the `modules/` folder of the reference build 2.1.337 and the code at the start commit `224cef4e`, which already holds the root spec's D45 and D46 and the approved F01 spec. The checks were run again after the merges of the integration tips `655b7792` (F09) and `de214a67` (F02 and F04); the code the proofs cite did not change in them.

## Method

- **Reference evidence, every row.** Each of the 154 quotes in `spec.md` and `research/surface.md` was searched as a literal string in the chunk its cell names. All 154 are there, and none is longer than 15 words.
- **Ledger proofs, every row.** Each of the draft's 63 distinct `<file>::<function>` proofs, and each proof this check added, was looked up as `fn <name>` in its file, as `make docs-check` looks it up. All exist.
- **Fixture gaps, every row.** Each of the 44 fixtures named in a gap was looked up in `apps/cli/src/` and `crates/ryuzi-engine/src/` and `apps/cli/tests/`, both as a loaded fixture (`common::fixture(...)`) and as a fixture whose recorded behaviour a test asserts without loading it.
- **Proof contents, 28 rows.** For the rows below, the cited tests were read to see whether each compares the fixture or the behaviour the row claims. The proofs that a script picked by name came first.
- **Ownership.** The surface list was compared with the drafts of the other families on their branches (`git show docs/rewrite-specs--<NN>:...`, read only), using the run's ownership rules for verifiers.

## Rows checked

| Row | What was checked | Result | Fix |
|---|---|---|---|
| R1 | the four proofs compare `print/stream-json-two-deltas.json` and `print/stdin-text.json` | holds | none |
| R2 | the two shell tests assert the spinner's token count, that no text shows before the block stops, and the completion row; `showTurnDuration` gates that row in the reference (`kd("showTurnDuration",!0)` in chunk-7efwbsvy.js) | mismatch: the setting that switches this row off was left to F02 | `showTurnDuration` joins R2, D12, the ownership list and the surface list; R2's gap states that Ryuzi accepts it without effect |
| R3 | the proofs compare the spinner, the collapse and the stream-json record, but none showed that the next request carries the thinking block with its signature | mismatch: one part of the row had no proof | added `apps/cli/tests/tool_loop.rs::environment_key_returns_signed_thinking_with_the_tool_call`, which asserts `{"type":"thinking","thinking":"Hmm.","signature":"c2ln"}` in the next request |
| R6 | `stream_json_reports_a_tool_call_and_its_result` compares the tool-then-text variant | holds | none |
| R7 | the two proofs compare `print/no-content-block-follow-up.json` and the follow-up rule; the three gap fixtures are loaded by no test | holds | none |
| R8 | the only proof was a unit test of the stop reason | weak: the integration test of the max-tokens variants was not cited | added `apps/cli/tests/stream_json.rs::a_reply_with_no_visible_output_is_followed_up_once` (variants `max-tokens-no-block-text` and `-sj`); the gap now says these cover only an empty reply at the limit |
| R9 | `a_stream_that_ends_after_its_stop_reason_completes_the_turn` compares the endings after `message_delta`; the four gap fixtures are loaded by no test | holds | none |
| R10 | both proofs assert one request and the terminal message after a cut | holds | none |
| R11 | the proof compares `print/connection-reset-after-response-start.json`, eleven cuts then one request without streaming | holds | none |
| R13 | `stall-row-120x40.json` and `stall-after-block-120x40.json` exist; the reference's row is `Waiting for API response · will retry in … · check your network` | holds | none |
| R15 | the three proofs compare all three variants of `print/interrupt-held-stream.json` (sj-ctrlc, sj-break, text-ctrlc) | mismatch: the gap named `ctrl-c-on-console.json` and `interrupt-text-output.json`, which record interrupts before the first delta, during a retry wait and during a tool call, R16's cases | the two fixtures move to R16's gap; R15 becomes `delivered` |
| R16 | `ctrl_c_before_the_first_event_ends_the_turn_as_interrupted` asserts the text-mode `Execution error` of `interrupt-text-output.json`'s before-first-event variant; its during-tool-call variant and `ctrl-c-on-console.json` are compared by no test | mismatch: see R15 | R16's gap names both |
| R17 | `esc_keeps_only_received_text_and_marks_interruption` checks only the transcript, not that the next request carries the partial text and the marker | weak | added `apps/cli/src/adapters/input/tui/tests.rs::waiting_escape_after_delivery`, which asserts the next request's partial text and `[Request interrupted by user]` |
| R18 | the three proofs compare the withdrawal before the first event and during a retry wait | holds | none |
| R19 | the proof asserts `No result recorded for 1 call` and the rejection in the next request | holds | none |
| R20 | `waiting_classic_shows_queue` only checks that the classic renderer draws a queued row, which is F02's subject | mismatch: a script-picked proof that does not show the row's behaviour | replaced by `apps/cli/src/adapters/input/tui/tests.rs::waiting_immediate_command_separates_prompts` (the queued prompt goes into the running Turn's next request) and `waiting_escape_after_delivery`; `waiting_keys_s_send_now` stays |
| R22 | the five proofs compare `print/retry-before-stream.json`, `print/invalid-key-401.json`, `print/connection-error-before-response.json`, `print/connection-reset-before-response.json` and `print/rate-limit-429.json` | holds | none |
| R23 | the three proofs compare the `retry-after` and `x-should-retry` fixtures they name; the two gap fixtures are loaded by no test | holds | none |
| R24 | `three_529s_in_a_row_end_the_turn` compares `retry-notice-terminal-stderr.json`, 529x3 | holds | none |
| R25 | the three proofs compare `error-401-120x40.json`, `draft-during-retry-wait-120x40.json` and `rate-limit-unified-429-120x40.json`; the claim that the first fails under load comes from the migration inventory's row for this ticket area | holds | none |
| R26 | both proofs compare `retry-notice-terminal-stderr.json`; `retry-notice-on-console.json` is loaded by no test | holds | none |
| R28 | the proofs assert the notice rows and the placeholders | holds | none |
| R32 | `failures-json-and-stream-json.json` is named only in a doc comment of `crates/ryuzi-engine/src/domain/turn/failure.rs`, not compared | holds | none |
| R34 | `esc_keeps_only_received_text_and_marks_interruption` does not look at any request | mismatch: a script-picked proof that does not show the row | replaced by `apps/cli/src/adapters/input/tui/tests.rs::waiting_escape_after_delivery` |
| R36 | `print_fallback_switches_only_after_three_overloads_to_a_different_model` compares `print/fallback-model-after-529.json` | holds | none |
| R38 | the two cited max-turns tests load `print/max-turns.json`; `turn-limit-stream.json` is loaded by no test | holds | none |
| R39 | the three proofs load `print/max-budget-usd.json` | holds | none |
| R41 | `cache_markers_and_fork_history_survive_resume_fork_and_continue` compares the cache markers of `context/cache-fork-print.json` | holds | none |

28 rows checked, 8 mismatches or weak proofs, all fixed.

Other fixes:

- spec.md, "Approaches considered": the env-var count read "57 environment variables share 18 rows"; 56 share the 18 `in` rows and R44 withdraws the 57th.
- spec.md, "Notes on the rows": `showTurnDuration` no longer appears among F02's items.

Checked and left as they are:

- D45: every option of the family is a root option of `chunk-ht86dyvc.js` and keeps the bare flag.
- D46: `/btw` and `/goal` have no `isEnabled` that disables them; no F05 item is registered but disabled.
- Vendor flags: prompt suggestions can be turned on by `CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION`, a local variable, so R42 stays `in`.
- The tests of `apps/cli/tests/print_interrupt.rs` return early, and pass, when synthetic Ctrl+C is not delivered to spawned children in the session. They prove R15 and R16 only where the console delivers the event.

## Boundary items

Items that another family's draft also lists, or that this family leaves to another. The orchestrator settles them when it compares the fifteen surface lists.

| Item | Listed by | Owner by the verifier's rules | Why |
|---|---|---|---|
| `showTurnDuration` | F02 R26 (approved and merged with ticket 08, so two approved specs list it until the cross-family pass) and F05 R2 | F05 | a setting key belongs to the family whose behaviour it changes; it gates the Turn's completion row |
| `--thinking`, `--max-thinking-tokens`, `alwaysThinkingEnabled`, `MAX_THINKING_TOKENS`, `CLAUDE_CODE_DISABLE_THINKING`, `CLAUDE_CODE_DISABLE_ADAPTIVE_THINKING`, `CLAUDE_CODE_DISABLE_ULTRATHINK`, `DISABLE_INTERLEAVED_THINKING` | F04 R38 and F05 R4 | F05 | F05's scope column names thinking specifically; F04's names effort |
| `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK`, `CLAUDE_CODE_NO_MODEL_FALLBACK` | F04 R29 and F05 R36 | F05 | F05's scope column names the fallback Model specifically; F04's names Model selection |
| `CLAUDE_ENABLE_BYTE_WATCHDOG_BEDROCK` | F04 R17 and F05 R13 | F05 | the stream watchdog is a Turn's streaming; the variable names one Provider only |
| `ENABLE_PROMPT_CACHING_1H_BEDROCK` | F04 R17, F07 R30 and F05 R41 | F05 | as the other caching variables, below |
| `promptCacheTtl`, `CLAUDE_CODE_PROMPT_CACHE_TTL`, `CLAUDE_CODE_MESSAGES_PROMPT_CACHE_TTL`, `DISABLE_PROMPT_CACHING` and its five per-Model variants, `ENABLE_PROMPT_CACHING_1H`, `FORCE_PROMPT_CACHING_5M` | F07 R29 and R30, and F05 R41 | F05 | no scope column names caching; the cache marks are part of every request a Turn sends, and F05 comes before F07 in family order (product-parity D24) |
| `CLAUDE_CODE_SUBAGENT_PROMPT_CACHE_TTL` | F07 R30; F05 leaves it to F12 | F12 | it changes sub-agents' requests only |
| `CLAUDE_CODE_GOAL_CHECKIN_MINUTES` | F08 R63 and F05 R43 | F05 | it governs the check-ins of `/goal`, which F05 owns; no tool owns the behaviour |
| `chat:cancel` and the other interrupt and queue keys | F02 | F02 | keybinding actions are F02's |
| `CLAUDE_CODE_TOTAL_TOKENS_REMINDER_*`, `CLAUDE_CODE_TURN_UPDATES` | left to F07 | F07 | they change the system prompt |
| `CLAUDE_CODE_RESUME_INTERRUPTED_TURN`, `CLAUDE_CODE_RESUME_INTERRUPTED_TURN_MAX_AGE_MS`, `CLAUDE_CODE_FIRST_CALL_THINKING_TITLES` | left to F06 | F06 | resume and Session titles |
| `CLAUDE_CODE_RATE_LIMIT_TIER`, `autoContinueAtUsageLimit`, `effortLevel`, `maxEffortLevel`, the effort variables | left to F04 | F04 | quota and effort |
| `CLAUDE_CODE_DISABLE_TURN_HANDOFF`, `CLAUDE_CODE_THINKING_RESUMPTION` | left to F14 | F14 | read for remote Sessions only |
| `spinnerVerbs`, `spinnerTipsEnabled`, `spinnerTipsOverride` | F02 | F02 | the spinner's look |
| the reply-drawing fixtures of the register part | F02 (spec D11) | F02 | drawing a reply on the screen is F02's; a fixture may be cited by both |

## Result

`spec.mjs check` reports no error after the fixes. The spec is approved with `spec.mjs approve --by "alfin-efendy (delegated to Claude)"`.
