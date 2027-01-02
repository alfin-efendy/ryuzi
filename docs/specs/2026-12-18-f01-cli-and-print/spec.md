---
title: "F01 CLI and print: process entry, print mode, input and output formats, stream records and debug output"
spec_id: f01-cli-and-print
status: in-progress
size: standard
created: 2026-12-18
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:3d5f0f93510dc36ff8f41f54570ef77c0f44d53a5fe1919eab83b53b1e604ef6"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F01 CLI and print: process entry, print mode, input and output formats, stream records and debug output

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F01: the argument parser and the root queries, print mode and its input rules, the output formats, the stream-json record shapes other than the control protocol, the exit status and the debug output. Each capability is one requirement row with its reference evidence and its scope. The state of each row (delivered, partial, measured or unmeasured) and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers. The family is the sample for F02 to F15.

## Intent and success

The family's story, from the root spec: "As a script author, I can invoke a command, supply a prompt or stream, and handle success or failure without scraping a terminal." Its distinguishing observation: "Compare separate stdout/stderr bytes, status and EOF for valid input, a missing option value and interrupted output. Structured records contain no UI decoration."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic".

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids and paths of the verbatim register parts.

## Goals, non-goals, anti-goals

- Goal: every F01 item the extraction method of the root spec returns is owned by one row here.
- Goal: a script author can tell from the ledger which parser, print and record behaviours Ryuzi matches today.
- Non-goal: closing a gap or measuring the reference again. Rows without a measurement stay `unmeasured`.
- Non-goal: the behaviour behind an option that only enters through the parser. A hidden option such as `--sdk-url` is parsed here (R9) and does its work in the family of its subject.
- Anti-goal: a record shape Ryuzi invents. A record Ryuzi writes has the reference's type, subtype and keys, or it is not written.

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | `--help` and `-h` at piped EOF print the root help on stdout in the recorded 80-column layout, with empty stderr, exit 0 and no profile or workspace entries. | chunk-ht86dyvc.js: "new wi("-h, --help""; research/register.md, the `--help` row | in; Deviates: ADR 0003 |
| **R2** | Help on a terminal is laid out for the terminal's width (80, 120 and below 80 columns), sets no mode, title or query, and leaves the console modes as they were. | chunk-ht86dyvc.js: "s.helpWidth??=e.isTTY?e.columns:void 0"; research/register.md, "F01 help on a terminal" | in; Deviates: ADR 0003 |
| **R3** | At the root, `help` is a prompt. A second operand (`help`, a command name or an unknown name) does not select command help. With piped output the prompt runs in print mode. | chunk-ht86dyvc.js: "this.commands.length>0&&!this.#a&&!this.#s(e)"; chunk-ht86dyvc.js: "P.action(async(w,k)=>"; chunk-ht86dyvc.js: "G=await re(w,T,o,I" | in |
| **R4** | `--version`, `-v` and `-V` print one version line; with `--help` in either order the version line wins; an operand after `--version` is accepted, and the recorded operand positions stay non-successful. | chunk-ht86dyvc.js: ""-v, --version","Output the version number""; research/register.md, the `--version` rows | in |
| **R5** | `--version --verbose` (and `-v --verbose`, `-V --verbose`) prints the version line, then `Commit: ` and the build's 40-character commit; a build without git metadata prints the version line only. | chunk-4kzdaxvx.js: "DD_SOURCEMAP_GROUP:"win32"}.GIT_SHA?["; research/register.md, the `--version --verbose` row | in |
| **R6** | An unknown option reports `error: unknown option '<option>'` on stderr with the recorded near-miss suggestion over the long option names, exit 1 and empty stdout. | chunk-ht86dyvc.js: "unknown option '${e}'${s}" | in |
| **R7** | An option without its required value, or with a value outside its choices, reports the parser error on stderr, exit 1, and sends no request. | chunk-ht86dyvc.js: "option '${E.flags}' argument missing" | in |
| **R8** | Combined short flags, attached values and unknown-option shapes (`-pc`, `-cp`, `-pd`, `--verbose=1`, `-vx`, `mcp --verison`) parse as the reference parses them. | chunk-ht86dyvc.js: ".option("-p, --print","Print response and exit (useful for pipes)."; research/register.md, the combined short flags rows | in |
| **R9** | The parser accepts every option that help omits, reports the missing value of each that takes one, and writes the recorded check messages of the hidden options. | chunk-ht86dyvc.js: "new wi("--sdk-url <url>","Use remote WebSocket endpoint for SDK I/O streaming"; research/register.md, the options hidden from help row | in; Deviates: ADR 0022 |
| **R10** | Root queries, parser errors and print input errors keep their status and stdout bytes, without a panic, when the stdout or stderr reader closes before the first write or early. | chunk-ht86dyvc.js: "new wi("-h, --help""; research/register.md, the closed reader rows | in |
| **R11** | The process exits 0 after a successful invocation and 1 after a refused invocation or a failed print run. | chunk-sk23fbq3.js: "process.exit(1)"; research/interaction-contract.md, "Entry and presentation" | in |
| **R12** | `-p` and `--print` take the prompt from the argument, from stdin, or from both joined by one LF with stdin unchanged; a repeated `-p` and any option order give the same run. | chunk-ht86dyvc.js: ".option("-p, --print","Print response and exit (useful for pipes)."; research/register.md, the argument-plus-stdin rows | in |
| **R13** | `-p` with no input, an empty prompt or input of whitespace only (Unicode whitespace included) writes the recorded error on stderr, exit 1, before any Provider setting is read and with no request. | chunk-jweyq8hm.js: "Input must be provided either through stdin or as a prompt"; chunk-jweyq8hm.js: "Input contained only whitespace. Provide a prompt" | in |
| **R14** | Large stdin is sent whole up to the recorded limit and refused beyond it as the reference refuses it. | chunk-jweyq8hm.js: "Input must be provided either through stdin or as a prompt"; research/register.md, the large stdin and input limit rows | in |
| **R15** | Input that is not valid UTF-8 (cut sequences, Latin-1, a byte order mark, UTF-16LE, lone surrogates) reaches the Provider as the reference sends it. | chunk-jweyq8hm.js: "Input must be provided either through stdin or as a prompt"; research/register.md, the non-UTF-8 input row | in |
| **R16** | Unreadable or terminal stdin, and a stdin pipe held open with no data, behave as recorded, including the warning after 3 seconds and the argv refusals that come before reading stdin. A pipe that nothing has connected to gives a warning with text input and an error with stream-json input. | chunk-gaks3nmw.js: "no stdin data received in 3s, proceeding without it"; changelog 2.1.339: "`-p` now warns there, and stream-json input exits with an error" | in |
| **R17** | The temporary root follows the recorded order of the temporary-directory variables (Ryuzi's own variable first, then TEMP, then TMP, then SystemRoot and windir). On Windows a short (8.3) name is replaced by the long one. | chunk-gw03y702.js: "CLAUDE_CODE_TMPDIR:()=>"; research/register.md, the temporary-directory rows; changelog 2.1.339: "temp paths to long names where `%TEMP%` has a short (8.3) name" | in; Deviates: ADR 0033 |
| **R18** | `--output-format` selects `text` (the default), `json` or `stream-json`; `text` writes the reply and one LF on stdout. | chunk-ht86dyvc.js: "new wi("--output-format <format>",'Output format (only works with --print)" | in |
| **R19** | `--output-format json` writes one compact JSON result object and LF, with the recorded 26 top-level keys in their order and the reference's escaping. `result` holds the whole answer, and `earlier_results` the answers of the earlier Turns when background work starts another Turn. | chunk-ht86dyvc.js: "new wi("--output-format <format>",'Output format (only works with --print)"; research/register.md, the json result row; changelog 2.1.353: "Added `earlier_results` to `claude -p --output-format json`"; changelog 2.1.352: "results holding only the last part of Claude's answer" | in |
| **R20** | `--output-format stream-json` in print mode requires `--verbose`, and writes one LF-terminated record per event: `system/init`, one `assistant` record per content block, `user` records for tool results and one `result` record. | chunk-jweyq8hm.js: "When using --print, --output-format=stream-json requires --verbose" | in |
| **R21** | The result record carries the subtype `success`, `error_during_execution`, `error_max_turns` or `error_max_budget_usd` with the recorded keys, in json and in stream-json, including a run without a key. A run in which a hook defers a call (f10/R5) ends with `stop_reason` `tool_deferred` and the call in `deferred_tool_use`, and a resume that cannot run the call with `terminal_reason` `tool_deferred_unavailable`. | chunk-ct0ywn12.js: "during_execution","error_max_turns","error_max_budget_usd","error_max_structured_output_retries"]; chunk-hmb9b88s.js: "deferred_tool_use:{id:Ie.toolUseID,name:Ie.toolName,input:Ie.toolInput}" | in |
| **R22** | `--json-schema <schema>` validates the final reply against a JSON Schema, returns it as structured output, and ends with `error_max_structured_output_retries` once the retries run out. | chunk-ht86dyvc.js: "new wi("--json-schema <schema>",'JSON Schema for structured output validation" | in |
| **R23** | `--input-format stream-json` reads user records one per line, runs them in order, joins the records queued behind a running Turn, and refuses a malformed line with the recorded message before any request. | chunk-ht86dyvc.js: "new wi("--input-format <format>",'Input format (only works with --print)" | in |
| **R24** | `--include-partial-messages` writes `stream_event` records for the partial chunks of a reply as they arrive. | chunk-ht86dyvc.js: ".option("--include-partial-messages","Include partial message chunks as they arrive" | in |
| **R25** | `--replay-user-messages` re-emits the user records read from stdin on stdout as an acknowledgment. | chunk-ht86dyvc.js: ".option("--replay-user-messages","Re-emit user messages from stdin back on stdout" | in |
| **R26** | `--include-hook-events` writes the hook lifecycle records (`hook_started`, `hook_progress`, `hook_response`). A Stop hook's summary is not written on stdout, with or without the option (D40). | chunk-ht86dyvc.js: ".option("--include-hook-events","Include all hook lifecycle events in the output stream" | in |
| **R27** | `--forward-subagent-text` forwards a sub-agent's text and thinking blocks as records with `parent_tool_use_id` set. | chunk-ht86dyvc.js: ".option("--forward-subagent-text","Forward subagent text and thinking blocks as assist" | in |
| **R28** | The `system/init` record carries every key the reference writes, with Ryuzi's values. | chunk-bdpdg51v.js: "type:"system",subtype:"init"" | in |
| **R29** | A Provider retry writes a `system/api_retry` record, and a Provider error a `system/api_error` record. | chunk-jweyq8hm.js: "type:"system",subtype:"api_retry"" | in |
| **R30** | Thinking deltas write `system/thinking_tokens`. In the recorded thinking Turn, the text is an `assistant` block. No separate `system/thinking` record appears. | chunk-7efwbsvy.js: "type:"system",subtype:"thinking_tokens""; chunk-ct0ywn12.js: "Rendered thinking content (the text itself, not the running token estimate" | in |
| **R31** | Notices write `system/informational`, `system/status` and `system/notification` records. | chunk-jweyq8hm.js: "type:"system",subtype:"informational"" | in |
| **R32** | Background and delegated work writes the task records (`task_started`, `task_updated`, `task_notification`, `task_progress`, `task_summary`, `background_tasks_changed`, `agents_killed`, `subagent_file_changes`). | chunk-s8tbmrxs.js: "type:"system",subtype:"task_started"" | in |
| **R33** | A refused Action writes `system/permission_denied` as recorded. The interactive retry notice `permission_retry` stays in the Session transcript. Local print emits no retry notice. See R39 for the hosted check and remote answers. | chunk-f1f52pf1.js: "type:"system",subtype:"permission_denied""; chunk-tghfrfc6.js: "onRetryDenials:(c,p)=>{r.applyMessageOp({type:"append",messages:[Mmd(c,l)" | in |
| **R34** | Model changes during a run write `system/model_fallback`, `model_refusal_fallback` and `model_refusal_no_fallback` records. `model_consent_fallback` follows a question about the vendor's usage credits, which Ryuzi does not ask, so it stays out (D46). `per_turn_effort_changed` tells that the effort per Turn, which init told as on, went off. | chunk-7pst6nva.js: "type:"system",subtype:"model_fallback"" | in |
| **R35** | After successful compaction, print writes `system/compact_boundary` followed by a `user` record carrying the summary. Selected memories write `system/memory_recall`. Print keeps the transcript notice `memory_saved` and the rewind entry `file_snapshot` off stdout. See R39 for missing attachments and R51 for the size warning. | chunk-nnhbb6n2.js: "subtype:"compact_boundary",uuid:h.uuid,compact_metadata:wWo(h.compactMetadata)"; chunk-zm3v3y1y.js: "isSynthetic:Ren(t)"; chunk-nnhbb6n2.js: "subtype:"memory_recall",mode:"select"" | in |
| **R36** | A local print Turn ends without the interactive transcript entries `system/turn_duration` and `away_summary` on stdout. The runner and host records belong to R39, preemption to R51 and thinking to R30. | chunk-7efwbsvy.js: "transcript.apply({type:"append",messages:[vco("; chunk-7efwbsvy.js: "transcript.apply({type:"append",messages:[Fmd(Ze)]})" | in |
| **R37** | Session state changes write `system/session_state_changed`, `session_title_changed`, `session_metadata`, `session_writes_lost`, `local_command`, `commands_changed`, `shell_cwd`, `start_folder`, `vcs_state_changed`, `checkpoint_done`, `rewind_stand_in`, `placed` and `dev_intent` records. | chunk-2nx44caz.js: "type:"system",subtype:"session_state_changed"" | in |
| **R38** | When the hooks are off for the run, by simple mode or by `disableAllHooks`, local print writes `system/ui_invalidate` with event `ui.render` in stream-json before `system/init` (D39). Local stream-json reports `plugin_install` during synchronous plugin startup, `system/elicitation_complete` for URL elicitation, `control_request_progress` for a side question and `peer_message_hold` for local peer delivery. Print queues scheduled prompts without the screen's `scheduled_task_fire`. Compare `task_list_statuses` separately from explicit TaskUpdate results. See R39 for host records. | chunk-jweyq8hm.js: "subtype:"ui_invalidate",event:"ui.render""; chunk-jweyq8hm.js: "rc?.({status:"started"}),sl=YP("; chunk-jweyq8hm.js: "subtype:"elicitation_complete""; chunk-jweyq8hm.js: "subtype:"control_request_progress""; chunk-jweyq8hm.js: "subtype:"peer_message_hold""; chunk-ct0ywn12.js: "subtype:x("task_list_statuses")" | in |
| **R39** | Ryuzi's own hosts supply `system/bridge_state`, `bridge_status`, `cloud_session_delta`, `cloud_session_status`, `mirror_error`, `code_change_published`, `feedback_draft_queued` and `voice_call_talk`. The same phase owns `permission_check_status`, `late_allow_not_run`, `inherited_asks_settled`, `file_attachments_missing`, `system/turn_starting`, `turn_began_before_init`, `ready_idle`, `turn_handoff_available`, `post_turn_summary`, `worker_shutting_down`, `tool_host_result` and all `ui_*` records except the local `ui_invalidate` in R38 (product-parity/D5, product-parity/D19, product-parity/D21, ADR 0025, ADR 0076). | chunk-37jzrm2a.js: "type:"system",subtype:"voice_call_talk""; chunk-2nx44caz.js: "this.teeStdout&&!this.isBridge"; chunk-jweyq8hm.js: "oBe(e.uiSurfaceChannel())" | deferred: server and web-app phase |
| **R40** | A tool's heartbeat writes a `tool_progress` record with its tool use id and tool name. | chunk-8r26603b.js: "yield{type:"tool_progress",tool_use_id:e.toolUseID" | in |
| **R41** | A rate limit writes a `rate_limit_event` record with its rate limit information. | chunk-zm3v3y1y.js: "return{type:"rate_limit_event",rate_limit_info:r" | in |
| **R42** | The remote I/O transport writes `keep_alive` records; it serves a remote host (product-parity/D5, ADR 0076). | chunk-2nx44caz.js: "this.write({type:"keep_alive"})" | deferred: server and web-app phase |
| **R43** | A Turn writes `prompt_suggestion` and `tool_use_summary` records when their features are on. | chunk-jweyq8hm.js: "{type:"prompt_suggestion",suggestion:_.suggestion"; chunk-apeq4vjx.js: "return{type:"tool_use_summary",summary:e" | in |
| **R44** | A programmatic host receives `auth_status` and `transcript_mirror` records when it asks for them. A line `update_environment_variables` that it writes to stdin is read and changes no variable of Ryuzi. | chunk-jweyq8hm.js: "{type:"auth_status",isAuthenticating:ne.isAuthenticating"; chunk-jweyq8hm.js: "o.write({type:"transcript_mirror",filePath:Q,entries:ne})"; chunk-c5fsrrt5.js: "type:"update_environment_variables",variables:" | in |
| **R45** | `-d`/`--debug [filter]`, `--debug-file <path>` and the debug environment variables write debug logs, filtered by category, without changing stdout. A path that starts with `~/` is in the home folder. | chunk-ht86dyvc.js: ".option("-d, --debug [filter]","Enable debug mode with optional category filtering"; changelog 2.1.339: "Fixed `~` not being expanded in some flags written with `=`" | in |
| **R46** | `-d2e`/`--debug-to-stderr` writes the debug lines on stderr and leaves stdout and the exit status unchanged. | chunk-ht86dyvc.js: "new wi("-d2e, --debug-to-stderr","(deprecated) Enable debug mode (to stderr)")" | in |
| **R47** | `/debug` turns on debug logging for the Session and starts a prompt that diagnoses it with Read, Grep and Glob. | chunk-q28p4etq.js: "name:"debug",readsOtherSessions:!0,menuDescription:"Turn on debug logging" | in |
| **R48** | A print run whose stdout reader closes finishes its Turn and exits as recorded, in text, json and stream-json. | chunk-ht86dyvc.js: ".option("-p, --print","Print response and exit (useful for pipes)."; research/register.md, the stdout closed row | in |
| **R49** | The temporary file-watch probe directory under the temporary root. | chunk-yx01g0pp.js: "fswatch-probe-${In(6).toString("hex")}" | Withdrawn (2026-12-18: not-copied: not applicable, ADR 0015) |
| **R50** | `/version`, which this build registers with `isEnabled:()=>!1`, so that no user or script can reach it. | chunk-apeq4vjx.js: "type:"local",name:"version",description:"Print the version this session is running" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R51** | `system/instruction_size_warning` and both reasons for `system/turn_preempted` require vendor flags that default off and have no local switch (product-parity/D46). | chunk-hmb9b88s.js: "if(!S(il,!1))return null"; chunk-ht17d8cf.js: "Rvl()&&S("tengu_zippy_spindle",!1)"; chunk-jweyq8hm.js: "S("tengu_structured_snowglobe",!1)===!0" | Withdrawn (2026-12-19: not-copied: not applicable, product-parity/D46) |
| **R52** | In print mode a prompt that starts with the name of a built-in command runs the command, or answers that it is not available in this environment. Only a command that is a prompt, such as `/debug`, starts a Turn, and a command that fails prints its error. | chunk-7ret7g8y.js: "opens an interactive panel and isn't available in this environment"; chunk-apeq4vjx.js: "supportsNonInteractive:!0"; changelog 2.1.341: "printing a blank line, instead of the error, when a built-in command such as `/compact` fails" | in |
| **R53** | A prompt argument without `-p` starts the shell and is submitted as its first input without a key press, also beside the other launch options, such as `--continue`, `--resume <id>` and `--model`. A prompt that begins with a command's name runs that command. What a start asks first, such as the folder trust, is asked before it. | chunk-ht86dyvc.js: ".argument("[prompt]","Your prompt",String)"; chunk-sk23fbq3.js: "initialMessage:ke?{message:Ue({content:String(ke)})" | in |
| **R54** | When stdout is not a terminal the run is print mode, also without `-p`. When stdout is a terminal and stdin is not, the run ends with two lines that say that the keyboard cannot be read. | chunk-qeekhzgc.js: "!process.stdout.isTTY}function m(e){let n=zk("-p",e)"; strings 2.1.358: "on Windows it can't fall back to the console for input yet" | in |

Acceptance examples:

- R1: Given a fresh profile and stdin, stdout and stderr piped, when `ryuzi --help` runs, then stdout equals `tests/fixtures/cli/root-help.json` after the substitutions of ADR 0001 and ADR 0003, stderr is empty and the exit status is 0.
- R6: Given `ryuzi --verison`, when it runs, then stderr is `error: unknown option '--verison'` and `(Did you mean --version?)`, stdout is empty and the exit status is 1.
- R12: Given `-p JOIN_ARGUMENT` and stdin `JOIN_STDIN\r\n`, when the run sends its request, then the prompt block is `JOIN_ARGUMENT\nJOIN_STDIN\r\n`.
- R13: Given `-p` with stdin at EOF and no key, when it runs, then stderr holds the no-input message, the exit status is 1, and no Provider request is sent.
- R53: Given a trusted folder, when `ryuzi "Say hello."` runs in a terminal, then the shell opens and the mock Provider receives one request with that prompt, without a key press.
- R20: Given `-p --output-format stream-json` without `--verbose`, when it runs, then stderr holds `Error: When using --print, --output-format=stream-json requires --verbose` and the exit status is 1.
- R23: Given two user records on stdin, the second sent while the first Turn runs, when the run ends, then the second record is joined into the Turn after the first, as `tests/fixtures/print/stream-json-input-batching.json` records.
- R46: Given `-p --debug-to-stderr` with a prompt on stdin, when the run ends, then stdout and the exit status equal those of the run without the option.

Notes on the rows:

- R1 and R2 also carry the `Commands:` rows that ADR 0060 adds for `combo` and `usage`; those commands belong to F04.
- R9 owns the parse and the check messages only. The effect of each hidden option belongs to the family of its subject, such as `--sdk-url` (F11), `--pool` and `--attach-serve` (F14) or `--init-only` (F10).
- R28 to R44 own the record shapes. The behaviour that makes a record (a retry, a hook, a task, a permission decision) belongs to the family of its subject, which cites the row here.

## Current state

The survey of 2026-12-17 traced 95 capabilities over F01 and F15 (notes in the run's research folder of the main checkout, `ref-f01-f15.md` and its detail file). For F01:

- The parser and the root queries are delivered and pinned by `apps/cli/tests/cli_root.rs`, `apps/cli/tests/cli_version.rs` and `apps/cli/tests/terminal_help.rs`. All 76 options hidden from help are listed in the parser with their check messages.
- Print mode reads the prompt from the argument and stdin, writes text, json and stream-json, and reads stream-json user records (`apps/cli/tests/print.rs`, `apps/cli/tests/stream_json.rs`).
- A prompt argument without `-p` ends in `ryuzi: unsupported invocation`, in a terminal and with piped output (R53, R54). Only the word `help` is answered with piped output (R3).
- Which records and options are built stands in [ledger.md](ledger.md). Open are R53 and R54, the built-in commands of print mode (R52) and the records that the open rows name. An accepted option whose effect is not built ends in `ryuzi: unsupported invocation`, exit 1. This is interim behaviour, not a requirement.
- The verbatim register part of this family is [research/register.md](research/register.md), and the interaction contract part is [research/interaction-contract.md](research/interaction-contract.md).

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- The root help's recorded facts: 315 LF-terminated lines piped at 80 columns, 66 option signatures and 19 command signatures (`tests/fixtures/cli/root-help.json`).
- The json result has 26 top-level keys in a fixed order (`tests/fixtures/print/json-result.json`).

## Approaches considered

1. **One row per observable capability, with the record subtypes grouped by the behaviour that makes them (chosen).** The 87 message subtypes share 17 rows, and each group can be delivered and ticketed as one piece. The surface list still names every subtype.
2. One row per message subtype. Rejected: 87 rows that differ only in a name, and tickets that cut the same writer 87 ways.
3. Leaving the record subtypes to the families whose behaviour makes them. Rejected: the root spec gives the stream-json record shapes to F01, and F01 comes first in family order (product-parity R6).

## Design

### Ownership in this family

- F01's options are the root options whose whole effect is the invocation, its input, its output or its debug output: `--print`, `--output-format`, `--input-format`, `--verbose`, `--json-schema`, `--include-partial-messages`, `--replay-user-messages`, `--include-hook-events`, `--forward-subagent-text`, `--debug`, `--debug-file`, `--debug-to-stderr`, `--help` and `--version`.
- The options of a subcommand belong to the family of that subcommand, written `<subcommand path> <flag>` (product-parity/D45). F01 lists none of them.
- Every message subtype belongs to F01, because the stream-json record shapes are F01's subject and F01 comes first in family order. The control subtypes belong to F11.
- The top-level record types other than the control protocol (`stream_event`, `tool_progress`, `rate_limit_event`, `keep_alive`, `prompt_suggestion`, `tool_use_summary`, `auth_status`, `transcript_mirror`, `update_environment_variables`) are `other` items of F01.

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F01 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- An option that Ryuzi parses but does not implement is refused with `ryuzi: unsupported invocation` and exit 1 until its row is delivered. The reference accepts it; the ledger row states the gap.
- A record Ryuzi writes keeps the reference's key order and escaping. A key whose value Ryuzi cannot know is written with the value the reference writes when it lacks it, as the fixture records, and never invented.
- A fixture that records a case no Ryuzi test compares leaves its row `partial` or `measured`, with the fixture named in the gap.
- The temporary file-watch probe (R49) is transient; ADR 0015 compares only the files left after exit.

## Testing decisions

- The seam is AS1 of the root spec: the executable with argv, pipes and a fresh profile, observed through stdout and stderr bytes, the exit status and the profile's entries. Help on a terminal (R2) is observed at AS2 on conhost (ADR 0001).
- Record shapes (R20 to R44) are compared at AS1 with the mock Provider, against the stream-json fixtures under `tests/fixtures/print/`.
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 25 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 25.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | Every message subtype is an F01 item, because the stream-json record shapes are F01's subject and F01 is first in family order | F01 owns all; each subtype goes to the family of the behaviour that makes it | F01 owns all | agent's call |
| D2 | F01 lists root options only, each by its bare flag; a subcommand's options belong to the subcommand's family, written `<subcommand path> <flag>` (product-parity/D45) | root only; every option by its flag | root only | agent's call |
| D3 | The 87 message subtypes share 17 rows, grouped by the behaviour that makes them | grouped; one row each | grouped | agent's call |
| D4 | The hosted and remote records (R39) and `keep_alive` (R42) are `deferred: server and web-app phase` under product-parity/D5 and product-parity/D19 | deferred; in | deferred | agent's call |
| D5 | The help rows (R1, R2) carry `Deviates: ADR 0003`, so that the identity spans appear on the deviation list | mark them; leave `in` as identity is an intended difference | mark them | agent's call |
| D6 | The temporary root row (R17) carries `Deviates: ADR 0033`, and the hidden option row (R9) `Deviates: ADR 0022` | mark them; leave `in` | mark them | agent's call |
| D7 | The file-watch probe (R49) is withdrawn as not applicable under ADR 0015 | withdrawn; in | withdrawn | agent's call |
| D8 | The env-var items of F01 are the names of the two env-var searches that name debug output, the temporary root, partial messages or structured output; the other names are left to the families of their subjects | this filter; every name read one by one | this filter | agent's call |
| D9 | `--verbose` belongs to F01, because print mode's stream-json needs it and F01 is first in family order | F01; F02 | F01 | agent's call |
| D10 | `/debug` belongs to F01, because its behaviour is debug output | F01; F03 | F01 | agent's call |
| D11 | `/version` belongs to F01 and is withdrawn as not applicable, because the reference registers it disabled (product-parity/D46) | withdrawn; in | withdrawn | agent's call |
| D12 | The `verbose` setting key belongs to F02, because its description is the tool output shown on the screen; `--verbose` stays in F01 (D9) | F02; F01 | F02 | agent's call |

| D13 | R3 follows the prompt action. In chunk-ht86dyvc.js the automatic `help [command]` requires `!this.#a`. The same module sets `P.action(async(w,k)=>` on the root with `[prompt]`. The parser passes only the first word as the prompt. The command family still owns `<command> --help`. | prompt; command help | prompt | agent's call |
| D14 | R33 keeps the print denial and excludes a retry from stdout. In chunk-tghfrfc6.js `onRetryDenials` appends `Mmd(c,l)` to the interactive transcript. In chunk-zm3v3y1y.js the `case"system"` conversion falls through to `return[]` for `permission_retry`. | transcript only; stream record | transcript only | agent's call |
| D15 | ADR 0025 omits the vendor check. ADR 0079 changes only Provider prose. Its `permission_check_status` moves from R33 to deferred R39 with auto mode (product-parity/D21, ADR 0076). In chunk-apeq4vjx.js `qr.hold()` waits on `VWe(g,h,!rr)`. In chunk-tdp1b5c7.js that reads `e.serverClassifierResults`. | deferred; in | deferred | agent's call |
| D16 | `late_allow_not_run` moves from R33 to deferred R39 under D4. In chunk-jweyq8hm.js the retirement path checks `await this.storedForNextWorker([_])` before reporting a refused late Allow. | deferred; in | deferred | agent's call |
| D17 | `inherited_asks_settled` moves from R33 to deferred R39 under D4. In chunk-jweyq8hm.js `reportKept:Se.isRemoteTransport()` gates the write. The worker reconciles parked requests because a `persisted control_response may arrive via SSE catch-up` (chunk-7pst6nva.js). | deferred; in | deferred | agent's call |
| D18 | R35 owns the summary `user` record. R20 names tool results and R25 acknowledges stdin. In chunk-nnhbb6n2.js `yield _e(h)` forwards the user message. In chunk-zm3v3y1y.js `Ren` tests `e.isCompactSummary`. | R35; R20 or R25 | R35 | agent's call |
| D19 | `instruction_size_warning` moves from R35 to withdrawn R51 under product-parity/D46. In chunk-hmb9b88s.js `il="tengu_jolly_aurora"` and `if(!S(il,!1))return null` default it off. No option, variable or setting enables it. In chunk-48dbct1s.js `S` reads `En(e,o,s,!0).value`. The same module has `getEnvironmentOverrides(){return null}` and `readConfigOverrides(){return}`. The `CLAUDE_INTERNAL_FC_OVERRIDES` reader `readEnvironmentOverrides` is never called. | withdrawn; in | withdrawn | agent's call |
| D20 | `file_attachments_missing` moves from R35 to deferred R39 under D4. In chunk-jweyq8hm.js `XU({isRemoteIO:e,uuid:o,attachments:s},h){if(e)iXt` gates the report. The other calls handle bridge follow-up files and bridge SDK input. | deferred; in | deferred | agent's call |
| D21 | R35 keeps the local memory and snapshot cases. In chunk-nnhbb6n2.js `h.attachment.fromTools===void 0` selects `memory_recall`. Auto memory waits for f07-context-and-memory/30. In chunk-apeq4vjx.js `f9r` makes the `memory_saved` notice. The same module saves `file_snapshot` with `await Mv([g]` for rewind. Neither has a branch in the converter of D14. | in; deferred | in | agent's call |
| D22 | R36 keeps the local output rule. In chunk-7efwbsvy.js `messages:[vco(` appends `turn_duration` to the transcript. The same module appends `messages:[Fmd(Ze)]` for `away_summary` on return to the screen. Neither goes through the print converter of D14. | transcript only; stream records | transcript only | agent's call |
| D23 | `turn_starting` moves from R36 to deferred R39 under D4. The writer uses `this.teeStdout&&!this.isBridge` and `this.teeActivity` in the runner transport (chunk-2nx44caz.js). | deferred; in | deferred | agent's call |
| D24 | `ready_idle` moves from R36 to deferred R39 under D4. The runner must request it with `CLAUDE_RUNNER_REPORT_READY_IDLE` and `U.sdkUrl!==void 0&&o.tellsRunner()` (chunk-jweyq8hm.js). | deferred; in | deferred | agent's call |
| D25 | `turn_handoff_available` moves from R36 to deferred R39 under D4. In chunk-2nx44caz.js `BBs` rejects a missing SDK URL or remote Session id with `reason:"not_managed_cloud_worker"`. Only admission supplies `turn_handoff` to `lr`. | deferred; in | deferred | agent's call |
| D26 | `post_turn_summary` moves from R36 to deferred R39 under D4. In chunk-7pst6nva.js the publisher requires `A.has("summary")`. In chunk-zq5ajjkk.js the remote worker, desktop and bridge have that sink. The local CLI test is `function qhc(){return!1}` and the shell has `repl:["headline"]`. | deferred; in | deferred | agent's call |
| D27 | `worker_shutting_down` moves from R36 to deferred R39 under D4. The bridge writes `F.write(S5i(x,"account_changed"))` or batches `S5i(x,zn)` at shutdown (chunk-70gnx6kr.js). | deferred; in | deferred | agent's call |
| D28 | `turn_preempted` moves from R36 to withdrawn R51 under product-parity/D46. Rapid follow-up needs `Rvl()&&S("tengu_zippy_spindle",!1)` (chunk-ht17d8cf.js). Restart needs `S("tengu_structured_snowglobe",!1)===!0` in `watchTurn` (chunk-jweyq8hm.js). Both flags default off. Neither has a local option, variable or setting through the flag reader of D19. | withdrawn; in | withdrawn | agent's call |
| D29 | `system/thinking` moves from R36 to R30. The schema calls it `Rendered thinking content` (chunk-ct0ywn12.js). The local writer emits `subtype:"thinking_tokens"` (chunk-7efwbsvy.js). The `thinking` case in `tests/fixtures/print/stream-json-thinking-and-tool.json` carries text in the assistant block. | R30; R36 | R30 | agent's call |
| D30 | `elicitation_complete` stays in R38 for f11-peer-and-control-protocols/60. The MCP notification supplies `mcp_server_name:Qe,elicitation_id:We` (chunk-jweyq8hm.js). | in; deferred | in | agent's call |
| D31 | `control_request_progress` stays in R38 for f11-peer-and-control-protocols/41 and its control envelope from f11-peer-and-control-protocols/02. In chunk-jweyq8hm.js `side_question` calls `MV(te,Hr)`. The same module writes `request_id:Q.request_id`. | in; deferred | in | agent's call |
| D32 | `plugin_install` stays in R38. In chunk-jweyq8hm.js `CLAUDE_CODE_SYNC_PLUGIN_INSTALL` triggers `rc?.({status:"started"})` before `sl=YP(`. This local startup path can run with an empty registry. Vendor account sync remains deferred under ADR 0076. | in; deferred | in | agent's call |
| D33 | `scheduled_task_fire` stays in R38 as a screen notice. In chunk-g2mfk55t.js `u9r` builds the notice for `s.apply({type:"append"`. Print queues `ge(ut.prompt,Zfo(ut)` (chunk-jweyq8hm.js). The firing cases wait for f12-background-and-delegated-work/33 and f12-background-and-delegated-work/34. | in; deferred | in | agent's call |
| D34 | `peer_message_hold` stays in R38 for f12-background-and-delegated-work/10. In chunk-jweyq8hm.js `o.laneOf(h)??"socket"` includes a local peer. The host's decision controls remain deferred in f11-peer-and-control-protocols, with the requests a host's own interface sends. | in; deferred | in | agent's call |
| D35 | `tool_host_result` moves from R38 to deferred R39 under D4. In chunk-zm3v3y1y.js `t.attachment.type==="tool_host_result_lines"` calls `kWo`, which requires `host:{name:e.host`. | deferred; in | deferred | agent's call |
| D36 | Except for the local `ui_invalidate` (D39), the `ui_*` records move from R38 to deferred R39 under D4 with the plugin UI host, whose surface requests f11-peer-and-control-protocols defers. In chunk-jweyq8hm.js the push and audio writers check `uiSurfaceChannel()`. The same module requires `CLAUDE_CODE_NOTIFICATIONS_HOST` for notification and cancellation. | deferred; in | deferred | agent's call |
| D37 | `task_list_statuses` stays in R38. The schema says `no TaskUpdate call shows the change` (chunk-ct0ywn12.js). In chunk-jweyq8hm.js `e.subtype==="task_list_statuses"` filters records. It does not write one. Record the local task case before adding output. | in; deferred | in | agent's call |
| D38 | `turn_began_before_init` moves from R36 to deferred R39 under D4. In chunk-2nx44caz.js `onTurnBeganBeforeInit` checks `this.teeStdout&&!this.isBridge` before writing to the runner. | deferred; in | deferred | agent's call |
| D39 | The local `ui_invalidate` stays in R38. It follows the hooks being off for the run and needs no plugin UI host. In `tests/fixtures/print/stream-json-plugin-install.json`, `sync-simple`, `sync-bare` and `bare` each write `system/ui_invalidate` with event `ui.render` before `system/init`. `tests/fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json` holds the same record with `disableAllHooks: true` and no simple mode (cases 0 to 3), and none where a project value of `false` turns the hooks on again (case 4). | in; deferred | in | agent's call |
| D40 | A Stop hook's summary is no stdout record. `tests/fixtures/extensions/stop-hook-stream-json-print.json` has `stopHookSummaryOnStdout: false`: with `--include-hook-events` the comparator writes `hook_started` and `hook_response` for each Stop invocation, and with or without the option it writes no `system/stop_hook_summary` on stdout. The summary rows go to the Session journal only (`tests/fixtures/extensions/stop-hook-print.json`). R26 follows the recording. | on stdout; journal only | journal only | agent's call |
| D41 | R52 is a row of its own. How print mode answers a built-in command is the invocation's subject (F01), and no row named it. What each command does belongs to the family of its subject (f03/D1) | a row in F01; a row in F03 | a row in F01 | agent's call |
| D42 | R16, R17, R19 and R45 follow the changelog of 2.1.339 to 2.1.353 (product-parity/D50): a pipe without a client, long names for a short `%TEMP%`, the whole answer with `earlier_results`, and `~` in a path option | follow the changelog; keep 2.1.337 | follow the changelog | agent's call |
| D43 | R53 and R54 are rows of their own. No row named the prompt argument without `-p`, and R3 holds only the word `help`. They belong here, because the invocation is F01's subject | rows in F01; rows in F02 and F06 | rows in F01 | agent's call |
| D44 | The members of a deferred call belong to R21, because the result record is F01's. f10-extensions-and-hooks/53 writes them with the behaviour (f10/R5) | R21; a row in F10 | R21 | agent's call |
| D45 | R44 says that `update_environment_variables` is a line that a host writes, as the reference reads it (chunk-f1f52pf1.js), and not a record that Ryuzi writes. f11-peer-and-control-protocols/02 answers it | a line that is read; a record | a line that is read | agent's call |
| D46 | R34 leaves two records out. `model_consent_fallback` is made after a person declines the vendor's usage credits for a Model (chunk-7pst6nva.js), and Ryuzi has none of the commands and questions for those credits (f04/R43, ADR 0038). `per_turn_effort_changed` tells only a change from on to off ("a change to true is reported only by system/init", chunk-ct0ywn12.js), and Ryuzi's init always said off. Changed on 2027-01-02: the reference's init says on for `claude-opus-5-5` (`tests/fixtures/print/stream-json-two-deltas.json`), which takes the level inside the conversation (`tests/fixtures/selection/effort-option-variable-cap-120x40.json`), and f04-provider-access-and-models/21 sends it there, so this record belongs to R34 and only the first stays out | leave both out; keep them as a gap that nothing closes | leave both out | agent's call |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 25).

## Out of scope

- The effect of the options F01 only parses (R9): their families own them.
- The control protocol and its subtypes: F11.
- Install, update, the diagnosis command and the other F15 subcommands, even where the survey listed them beside F01.
- Ryuzi-only commands and options (`ryuzi usage`, `ryuzi combo`, `--account`, `--yolo`): their families own them.

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md); interaction contract part: [research/interaction-contract.md](research/interaction-contract.md)
- ADRs: [0003](../../adr/0003-substitute-identity-in-root-help.md), [0012](../../adr/0012-embed-the-build-commit.md), [0015](../../adr/0015-compare-persistent-files-not-transient-ones.md), [0022](../../adr/0022-substitute-hosted-service-spans-in-hidden-option-messages.md), [0033](../../adr/0033-without-any-temporary-root-variable-create-none.md), [0037](../../adr/0037-keep-protocol-keys-and-substitute-product-values.md), [0038](../../adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md), [0060](../../adr/0060-show-subscription-quota-and-reset-credits-in-usage.md)
