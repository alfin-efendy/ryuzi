# Surface: F05 Turns and streaming

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F05, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family".

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--fallback-model` | option | chunk-ht86dyvc.js: ".option("--fallback-model <model>"" | R36 |
| `--max-budget-usd` | option | chunk-ht86dyvc.js: "new wi("--max-budget-usd <amount>"" | R39 |
| `--max-turns` | option | chunk-ht86dyvc.js: "new wi("--max-turns <turns>"" | R38 |
| `--prompt-suggestions` | option | chunk-ht86dyvc.js: "new wi("--prompt-suggestions [value]"" | R42 |
| `--task-budget` | option | chunk-ht86dyvc.js: "new wi("--task-budget <tokens>"" | R40 |
| `--thinking-display` | option | chunk-ht86dyvc.js: "new wi("--thinking-display <display>"" | R5 |
| `/btw` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"btw",description:"Ask a side question without interrupting Claude" | R21 |
| `/goal` | slash-command | chunk-j4tysghb.js: "type:"local-jsx",name:"goal",description:"Set a goal Claude checks before stopping" | R43 |
| `fallbackModel` | setting-key | chunk-w5hzhzjk.js: "fallbackModel:()=>" | R36 |
| `modelProposedGoals` | setting-key | chunk-w5hzhzjk.js: "modelProposedGoals:()=>" | R43 |
| `promptSuggestionEnabled` | setting-key | chunk-w5hzhzjk.js: "promptSuggestionEnabled:()=>" | R42 |
| `showThinkingSummaries` | setting-key | chunk-w5hzhzjk.js: "showThinkingSummaries:()=>" | R5 |
| `showTurnDuration` | setting-key | chunk-w5hzhzjk.js: "showTurnDuration:()=>" | R2 |
| `API_FORCE_IDLE_TIMEOUT` | env-var | chunk-gw03y702.js: "API_FORCE_IDLE_TIMEOUT:()=>dM" | R13 |
| `API_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "API_TIMEOUT_MS:()=>bM" | R14 |
| `CLAUDE_BYTE_STREAM_IDLE_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_BYTE_STREAM_IDLE_TIMEOUT_MS:()=>zM" | R13 |
| `CLAUDE_CODE_DISABLE_HELD_MESSAGE_RECOGNITION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_HELD_MESSAGE_RECOGNITION:()=>eN" | R45 |
| `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK:()=>FP" | R36 |
| `CLAUDE_CODE_DISABLE_NESTED_USER_REPAIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_NESTED_USER_REPAIR:()=>ye" | R45 |
| `CLAUDE_CODE_DISABLE_NONSTREAMING_FALLBACK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_NONSTREAMING_FALLBACK:()=>Ve" | R11 |
| `CLAUDE_CODE_DISABLE_REFUSAL_FALLBACK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_REFUSAL_FALLBACK:()=>ze" | R37 |
| `CLAUDE_CODE_DISABLE_REFUSAL_RETRY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_REFUSAL_RETRY:()=>$e" | R37 |
| `CLAUDE_CODE_DISABLE_REPLAYED_THINKING_PROBE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_REPLAYED_THINKING_PROBE:()=>qe" | R29 |
| `CLAUDE_CODE_DISABLE_STOP_OF_HELD_MESSAGES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_STOP_OF_HELD_MESSAGES:()=>tN" | R45 |
| `CLAUDE_CODE_DISABLE_STREAM_DAMAGE_CHECK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_STREAM_DAMAGE_CHECK:()=>_e" | R12 |
| `CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING:()=>Ks" | R6 |
| `CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION:()=>Js" | R42 |
| `CLAUDE_CODE_FIRST_CALL_THINKING_TITLES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FIRST_CALL_THINKING_TITLES:()=>dn" | R45 |
| `CLAUDE_CODE_FORCE_MID_CONVERSATION_SYSTEM` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORCE_MID_CONVERSATION_SYSTEM:()=>ED" | R45 |
| `CLAUDE_CODE_FORWARD_USER_INTENT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORWARD_USER_INTENT:()=>Or" | R45 |
| `CLAUDE_CODE_GOAL_CHECKIN_MINUTES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GOAL_CHECKIN_MINUTES:()=>mN" | R43 |
| `CLAUDE_CODE_MAIN_REPLY_HOLD_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAIN_REPLY_HOLD_MS:()=>kM" | R45 |
| `CLAUDE_CODE_MAX_OUTPUT_TOKENS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAX_OUTPUT_TOKENS:()=>IM" | R8 |
| `CLAUDE_CODE_MAX_RETRIES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAX_RETRIES:()=>UM" | R30 |
| `CLAUDE_CODE_MAX_TURNS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAX_TURNS:()=>MM" | R38 |
| `CLAUDE_CODE_NO_MODEL_FALLBACK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_NO_MODEL_FALLBACK:()=>mP" | R36 |
| `CLAUDE_CODE_NONSTREAMING_TIMEOUT_RETRIES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_NONSTREAMING_TIMEOUT_RETRIES:()=>HM" | R11 |
| `CLAUDE_CODE_OVERLOADED_RETRY_BASE_DELAY_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OVERLOADED_RETRY_BASE_DELAY_MS:()=>GM" | R30 |
| `CLAUDE_CODE_OVERLOADED_RETRY_MAX_DELAY_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OVERLOADED_RETRY_MAX_DELAY_MS:()=>mM" | R30 |
| `CLAUDE_CODE_OVERLOADED_RETRY_MAX_WAIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OVERLOADED_RETRY_MAX_WAIT_MS:()=>FM" | R30 |
| `CLAUDE_CODE_REFUSAL_FALLBACK_CATCH_ALL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_REFUSAL_FALLBACK_CATCH_ALL:()=>_s" | R37 |
| `CLAUDE_CODE_RESULT_NONCE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESULT_NONCE:()=>yR" | R45 |
| `CLAUDE_CODE_RETRY_WATCHDOG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RETRY_WATCHDOG:()=>oa" | R31 |
| `CLAUDE_CODE_RETRY_WATCHDOG_END_AT_ADMIN_LIMIT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RETRY_WATCHDOG_END_AT_ADMIN_LIMIT:()=>ea" | R31 |
| `CLAUDE_CODE_RETRY_WATCHDOG_MAX_SUBAGENT_MODEL_LIMIT_WAIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RETRY_WATCHDOG_MAX_SUBAGENT_MODEL_LIMIT_WAIT_MS:()=>Ea" | R31 |
| `CLAUDE_CODE_RETRY_WATCHDOG_MAX_USAGE_LIMIT_WAIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RETRY_WATCHDOG_MAX_USAGE_LIMIT_WAIT_MS:()=>ta" | R31 |
| `CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS:()=>_a" | R31 |
| `CLAUDE_CODE_RETRY_WATCHDOG_SCOPE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RETRY_WATCHDOG_SCOPE:()=>sa" | R31 |
| `CLAUDE_CODE_RETRY_WATCHDOG_USAGE_LIMIT_RECHECK_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RETRY_WATCHDOG_USAGE_LIMIT_RECHECK_MS:()=>ra" | R31 |
| `CLAUDE_CODE_SILENT_TURN_REMINDER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SILENT_TURN_REMINDER:()=>un" | R35 |
| `CLAUDE_CODE_SILENT_TURN_REMINDER_SECONDS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SILENT_TURN_REMINDER_SECONDS:()=>Hn" | R35 |
| `CLAUDE_CODE_SILENT_TURN_REMINDER_TEXT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SILENT_TURN_REMINDER_TEXT:()=>Gn" | R35 |
| `CLAUDE_CODE_SILENT_TURN_REMINDER_TURNS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SILENT_TURN_REMINDER_TURNS:()=>bn" | R35 |
| `CLAUDE_CODE_STALL_TIMEOUT_MS_FOR_TESTING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STALL_TIMEOUT_MS_FOR_TESTING:()=>tI" | R44 |
| `CLAUDE_CODE_STOP_HOLD_SECONDS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STOP_HOLD_SECONDS:()=>zN" | R45 |
| `CLAUDE_CODE_STREAMED_BUMBLEBEE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STREAMED_BUMBLEBEE:()=>Rn" | R45 |
| `CLAUDE_CODE_STREAMED_BUMBLEBEE_TEXT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STREAMED_BUMBLEBEE_TEXT:()=>pn" | R45 |
| `CLAUDE_CODE_TAG_ISMETA_MESSAGES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TAG_ISMETA_MESSAGES:()=>wD" | R45 |
| `CLAUDE_CODE_THINKING_DISPLAY_UPDATES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_THINKING_DISPLAY_UPDATES:()=>Fn" | R5 |
| `CLAUDE_CODE_UNWATCHED_REPLY_HOLD_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_UNWATCHED_REPLY_HOLD_MS:()=>XM" | R45 |
| `CLAUDE_ENABLE_BYTE_WATCHDOG` | env-var | chunk-gw03y702.js: "CLAUDE_ENABLE_BYTE_WATCHDOG:()=>fM" | R13 |
| `CLAUDE_ENABLE_BYTE_WATCHDOG_BEDROCK` | env-var | chunk-gw03y702.js: "CLAUDE_ENABLE_BYTE_WATCHDOG_BEDROCK:()=>KM" | R13 |
| `CLAUDE_ENABLE_STREAM_WATCHDOG` | env-var | chunk-gw03y702.js: "CLAUDE_ENABLE_STREAM_WATCHDOG:()=>WM" | R13 |
| `CLAUDE_SLOW_FIRST_BYTE_MS` | env-var | chunk-gw03y702.js: "CLAUDE_SLOW_FIRST_BYTE_MS:()=>qM" | R13 |
| `CLAUDE_STREAM_FIRST_BYTE_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_STREAM_FIRST_BYTE_TIMEOUT_MS:()=>$M" | R13 |
| `CLAUDE_STREAM_IDLE_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_STREAM_IDLE_TIMEOUT_MS:()=>QM" | R13 |
| `FALLBACK_FOR_ALL_PRIMARY_MODELS` | env-var | chunk-gw03y702.js: "FALLBACK_FOR_ALL_PRIMARY_MODELS:()=>GP" | R36 |
| `anthropic-ratelimit-unified-representative-claim` | other | chunk-1b4j8rqh.js: "anthropic-ratelimit-unified-representative-claim" | R27 |
| `API Error` | other | chunk-1b4j8rqh.js: "var gf="API Error"" | R28 |
| `API Error: Request was aborted.` | other | chunk-612xhxs5.js: "API Error: Request was aborted." | R16 |
| `Connection lost mid-response. The response above may be incomplete.` | other | chunk-apeq4vjx.js: "Connection lost mid-response. The response above may be incomplete." | R9 |
| `Correction to the text above: this call was stopped while running` | other | strings 2.1.358: "Correction to the text above: this call was stopped while running, not refused" | R19 |
| `does not support image input` | other | changelog 2.1.354: "failing with "does not support image input" after an image reached a model" | R29 |
| `Error: Exceeded USD budget` | other | chunk-jweyq8hm.js: "Error: Exceeded USD budget (${this.limits.maxBudgetUsd})" | R39 |
| `Error: Reached max turns` | other | chunk-jweyq8hm.js: "Error: Reached max turns (${this.limits.maxTurns})" | R38 |
| `Execution error` | other | chunk-jweyq8hm.js: "s="Execution error";break}" | R15 |
| `Invalid API key · Fix external API key` | other | chunk-apeq4vjx.js: "Kio="Invalid API key" | R28 |
| `Once fixed, resend your message` | other | chunk-7efwbsvy.js: "var kRe="Once fixed, resend your message"" | R28 |
| `Once fixed, send a message` | other | strings 2.1.358: "Once fixed, send a message" | R28 |
| `Output token limit hit while you were still reasoning` | other | chunk-612xhxs5.js: "Output token limit hit while you were still reasoning, before this response produced any text" | R8 |
| `Output token limit hit. Resume directly` | other | chunk-612xhxs5.js: "Output token limit hit. Resume directly" | R8 |
| `Press up to edit queued messages` | other | chunk-7efwbsvy.js: "Press up to edit queued messages" | R20 |
| `Repeated 529 Overloaded errors` | other | chunk-apeq4vjx.js: "$Ke="Repeated 529 Overloaded errors"" | R24 |
| `[Request interrupted by user]` | other | chunk-apeq4vjx.js: "\[Request interrupted by user[^\]]*\]" | R34 |
| `Request timed out` | other | chunk-apeq4vjx.js: "ion="Request timed out"" | R14 |
| `Resend your message to try again` | other | chunk-7efwbsvy.js: "try_again:"Resend your message to try again"" | R28 |
| `retry-after` | other | chunk-00e0r7x5.js: "retryAfter:e.headers?.get?.("retry-after")" | R23 |
| `retrying in` | other | chunk-d6s07s7y.js: "retrying in ${W}${Z}" | R25 |
| `Retrying without streaming.` | other | chunk-7pst6nva.js: "Retrying without streaming." | R11 |
| `Slow first byte: no stream chunk` | other | chunk-apeq4vjx.js: "Slow first byte: no stream chunk" | R13 |
| `Stream failed as damaged` | other | chunk-apeq4vjx.js: "Stream failed as damaged" | R12 |
| `Stream idle timeout - no chunks received` | other | chunk-apeq4vjx.js: "Stream idle timeout - no chunks received" | R13 |
| `Stream idle timeout - partial response received` | other | chunk-apeq4vjx.js: "Stream idle timeout - partial response received" | R13 |
| `Switched to ${s} because ${o} is not available` | other | chunk-7pst6nva.js: "Switched to ${s} because ${o} is not available" | R36 |
| `Switched to ${s} due to high demand for ${o}` | other | chunk-7pst6nva.js: "Switched to ${s} due to high demand for ${o}" | R36 |
| `The user sent a new message while you were working:` | other | chunk-612xhxs5.js: "The user sent a new message while you were working:" | R20 |
| `Waiting for API response` | other | chunk-d6s07s7y.js: "message:"Waiting for API response"" | R13 |
| `What should Claude do instead?` | other | chunk-d6s07s7y.js: "function zd(){return"What should Claude do instead?"}" | R17 |
| `x-should-retry` | other | chunk-00e0r7x5.js: "e.headers?.get?.("x-should-retry")!=="false"" | R23 |
| `[Your previous response had no visible output. Please continue and produce a user-visible response.]` | other | chunk-612xhxs5.js: "[Your previous response had no visible output. Please continue and produce" | R7 |

## Completeness

Searched, on 2026-12-18 in the `modules/` folder of the reference build 2.1.337, with the commands of the root spec; every count equals the root spec's count of the same day:

- `option`: 124 `.option(` registrations and 121 `new wi(`/`new ekt(` lines over the five option files. F05 takes the 8 root options of `chunk-ht86dyvc.js` whose effect is a Turn's thinking, fallback Model, limits, budgets or suggestions (spec, "Ownership in this family"). `--effort`, `--fast-mode` and `--advisor` are F04's, `--autocompact` is F07's, and every subcommand option belongs to its subcommand's family.
- `subcommand`: 77 `.command(` lines. None is F05's.
- `slash-command`: 101 names. F05 takes `/btw` and `/goal` (spec D6). `/fast` and `/effort` are F04's, `/recap` is F06's, `/stop` stops a background Session (F12), and `/compact` is F07's.
- `keybinding-action`: 178 strings. None is F05's: the keys that interrupt, queue or send now are F02's (spec, "Ownership in this family").
- `setting-key`: 237 members. F05 takes `alwaysThinkingEnabled`, `showThinkingSummaries`, `showTurnDuration` (spec D12), `fallbackModel`, `promptCacheTtl`, `promptSuggestionEnabled` and `modelProposedGoals`. `spinnerVerbs`, `spinnerTipsEnabled` and `spinnerTipsOverride` are the screen's (F02), `effortLevel` and `maxEffortLevel` are F04's, `autoContinueAtUsageLimit` is quota (F04), `subagentPromptCacheTtl` is F12's (spec D7), and the `@internal` keys `totalTokensReminder`, `totalTokensReminderAfterUserTurn` and `totalTokensReminderBudget` change the system prompt (F07).
- `env-var`: 1427 registry names and 390 `process.env` names. F05 takes the 57 names of spec D4, each read where the modules use it; all 57 are registry names, quoted from `chunk-gw03y702.js`.
- `hook-event`: 35 names. None is F05's; the Stop and other hook events are F10's.
- `tool`: 52 files and 93 definitions. None is F05's. `tool-input-key` was not read for F05, because F05 owns no tool.
- `message-subtype`: 83 type and subtype pairs and 5 result variants. None is listed here: all 87 are F01's (f01 D1). The rows here cite the record rows of F01 in spec.md, "Notes on the rows".
- `control-subtype`: 111 and 177. None is F05's; `interrupt` and the other control subtypes are F11's.
- `other`: the interruption, error, retry, stall, timeout, limit and follow-up strings and the two retry headers, read in the chunks named in their rows, found by searching the modules for the texts the register part records (`What should Claude do instead`, `retrying in`, `Waiting for API response`, `API Error`, `Repeated 529`, `Reached max turns`, `Exceeded USD budget`, `no visible output`, `Output token limit`, `Retrying without streaming`, `Connection lost mid-response`, `Stream idle timeout`, `Slow first byte`, `Stream failed as damaged`, `Request timed out`, `queued messages`, `x-should-retry`, `retry-after`, `representative-claim`).

Not reached:

- The env-var names that spec D4's filter did not select were not read one by one. Names whose effect may touch a Turn but whose name does not show it are left to the families that read them. These names matched the filter's words and were left to other families after reading: `CLAUDE_CODE_DISABLE_TURN_HANDOFF` (a remote handoff, F14), `CLAUDE_CODE_RATE_LIMIT_TIER` (the account's tier, F04), `CLAUDE_CODE_THINKING_RESUMPTION` (read only for remote Sessions, F14), `CLAUDE_CODE_FIRST_CALL_THINKING_TITLES` (Session titles, F06), `CLAUDE_CODE_TURN_UPDATES` (the system prompt's reply style, F07), `CLAUDE_CODE_RESUME_INTERRUPTED_TURN` and `CLAUDE_CODE_RESUME_INTERRUPTED_TURN_MAX_AGE_MS` (resume, F06), `CLAUDE_CODE_TOTAL_TOKENS_REMINDER_AFTER_USER_TURN` and `CLAUDE_CODE_TOTAL_TOKENS_REMINDER_BUDGET` (the system prompt, F07), `CLAUDE_CODE_SUBAGENT_PROMPT_CACHE_TTL` (sub-agents, F12), `CLAUDE_CODE_EFFORT_LEVEL`, `CLAUDE_CODE_SUBAGENT_EFFORT`, `CLAUDE_CODE_ALWAYS_ENABLE_EFFORT` and `CLAUDE_CODE_MAX_EFFORT_REMINDER` (effort, F04), and `CLAUDE_CODE_STREAMED_BUMBLEBEE` and `CLAUDE_CODE_STREAMED_BUMBLEBEE_TEXT` (a feature-flagged message whose subject was not established).
- The `other` kind has no exhaustive search: the strings listed are those the register part records and those found next to them. Other error texts of the API error formatter in `chunk-apeq4vjx.js` and `chunk-1b4j8rqh.js` (for example the credit-balance and gateway messages) were not listed one by one; R28 owns them.
- The keys of each record a Turn writes are F01's and were not read here.
- The final review of 2026-12-18 compared every name the searches print, and every boundary item, with the fifteen surface lists (product-parity D47). It added 13 rows here (13 `env-var`) under R45. Names that are no product item are listed in [not-product-items.md](../../2026-12-17-product-parity/research/not-product-items.md) of the root spec.
- Reading of 2027-01-01 against 2.1.358 (product-parity D50), from its changelog and the strings of its executable: no new option, setting or variable of F05, and three new texts. `Once fixed, resend your message` and `Resend your message to try again` are not in the strings of 2.1.358. Their rows stay until a run of 2.1.358 shows what stands in their place (ticket 18). `CLAUDE_CODE_FIRST_CALL_THINKING_TITLES` is gone too and was withdrawn already (R45). Two texts of 2.1.337 that the first reading left out were added under R8 and R36.
