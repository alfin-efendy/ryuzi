# Verification: F06 Sessions and history

The second agent's check of the draft (R10 of the docs-restructure-parity-audit spec), on 2026-12-18. The agent started with a fresh context and read only this folder, the reference (the `modules/` folder of the reference build 2.1.337, searched, never run) and the code of the repository. No earlier report of this ticket existed.

## Method

- Every reference evidence quote of `spec.md` and `research/surface.md` (88 distinct quotes in the draft, 89 after the fixes) was searched as fixed text in the chunk it names, and its length checked against the 15-word limit.
- Every proof of `ledger.md` was looked up: each `apps/cli/tests/<file>.rs::<function>` and `src/<file>::<function>` as a `fn` in that file, and each fixture path as a file of `tests/fixtures/`. All exist.
- The cited tests of the rows below were read to see whether they compare the fixture or the behaviour the row names.
- The option counts of the root spec's extraction commands were rerun (124 and 121 distinct registrations, equal to the root spec), and the option names holding `session`, `resume`, `fork`, `rewind`, `continue` or `name` were read one by one.
- The ownership calls D4, D5, D6 and D11 were compared with the scope columns of the root spec's family table and with the run's rule that the specific scope wins. The drafts of F02, F05 and F08 were read read-only for boundary items.

## Rows checked

26 requirement rows, four decisions, and the surface list.

| Row | Checked against | Result |
|---|---|---|
| R1 | `chunk-37jzrm2a.js`, `chunk-s76dz0sg.js`; `apps/cli/tests/sessions.rs::print_creates_one_session_named_by_its_id` | matches |
| R2 | `chunk-sk23fbq3.js`: `No conversation found to continue`; the three tests exist and reopen the newest Session | matches |
| R3 | `chunk-sk23fbq3.js`; `apps/cli/tests/stream_json.rs::stream_json_print_missing_resume` compares `tests/fixtures/print/session-open-refusals.json` | mismatch 1 |
| R4 | `chunk-a0n7jvjg.js`, `chunk-nba0gj6y.js`; the picker tests exist | matches |
| R5 | `apps/cli/tests/sessions.rs::print_forks_keep_the_original_request_ancestry` compares the parent bytes before and after; `apps/cli/tests/terminal_sessions.rs::the_shell_forks_history_without_changing_the_parent` replays `interactive-forks-and-ids` launches 2 and 3 | matches |
| R6 | `chunk-8wnzpmd9.js`; `apps/cli/tests/terminal_sessions.rs::session_id_names_a_new_shell_session_and_its_refusals_leave_the_console_named` compares `tests/fixtures/sessions/interactive-forks-and-ids-120x40.json` | mismatch 1 |
| R7 | `chunk-8wnzpmd9.js`: `Error: --no-session-persistence only works with --print.` | matches |
| R8 | `chunk-w02vvyx8.js`; `apps/cli/tests/sessions.rs::print_reopens_a_killed_action_with_its_outcome_unknown_and_never_runs_it_again` checks the error `tool_result` and that the command does not run again | matches |
| R9 | `chunk-jweyq8hm.js`; `apps/cli/tests/sessions.rs::print_reopens_a_torn_last_record_as_the_comparator_does` | mismatch 2 |
| R10 | `chunk-s76dz0sg.js`; register part "Concurrent writers"; the two print tests | mismatch 3 |
| R11 | `chunk-jweyq8hm.js`; `chunk-ct0ywn12.js` | mismatch 4 |
| R13 | `apps/cli/tests/sessions.rs::print_refuses_unbound_legacy_and_shell_history_before_dispatch` | mismatch 5 |
| R17 | `chunk-cve7j00x.js`; `crates/ryuzi-engine/src/domain/command.rs` lists `rename` with alias `name` | mismatch 1 |
| R18 | `apps/cli/tests/terminal_sessions.rs::exports_and_clear_act_on_the_selected_history` | matches |
| R19 | `chunk-6wm56x2x.js` | mismatch 1 |
| R22 | `chunk-apeq4vjx.js`; `apps/cli/tests/terminal_sessions.rs::rewind_both_restores_the_files_and_branches` compares `tests/fixtures/sessions/rewind-both-120x40.json` | matches |
| R23 | the root spec's scope columns; the F08 draft's R45 and D5; `chunk-7efwbsvy.js` | mismatch 6 |
| R26 | `chunk-a14k6j9k.js`; `crates/ryuzi-engine/src/adapters/output/settings.rs` accepts `cleanupPeriodDays` and nothing reads it | matches |
| R28 | `apps/cli/tests/terminal_composer.rs::composer_editing_submits_the_paste_to_the_main_model` compares the `display` of each `history.jsonl` record | matches |
| R29 | `chunk-7efwbsvy.js`: `CLAUDE_CODE_FORCE_SESSION_PERSISTENCE` ends the child-marker check | matches |
| R30 | `chunk-nwkv1jsp.js`; `/recap` has no `isEnabled`; `awaySummaryEnabled` is read from the settings | matches |
| R31 | `chunk-7efwbsvy.js`: the thresholds are read only after `S("tengu_gleaming_fair_reuse",!1)` | mismatch 7 |
| R38 | `chunk-apeq4vjx.js`; `crates/ryuzi-engine/src/domain/command.rs` lists `insights` | matches |
| R39 | `chunk-19h2agpx.js`; register part "Permission modes across ..."; `apps/cli/tests/terminal_sessions.rs::permission_mode_on_resume_and_continue` compares `tests/fixtures/settings/permission-default-mode-first-prompt-120x40.json` | mismatch 8 |
| R40 | `chunk-apeq4vjx.js`; the F08 draft's R21 owns the TodoWrite tool | matches |
| R41 | `chunk-gw03y702.js`: the only occurrence of `ENABLE_SESSION_PERSISTENCE` is its registry entry | matches |
| D4 | the scope columns of F06 (fork, rewind) and F08 (checkpoints) | mismatch 6 |
| D5 | F13's scope column: "local terminal and clipboard integration" | matches: `/copy` stays F13's |
| D6 | no scope column names a recap or `/insights`; the F05 draft leaves `/recap` to F06 | matches |
| D11 | F08's scope column names permission modes, F06's resume; the subject of R39 is what a reopen restores, and the F08 draft does not claim it | matches |
| Surface | the option names holding `session` | mismatch 9 |

## Mismatches and fixes

1. **Quotes written with `'` where the reference has a backtick.** Five quotes were not in their chunks as written, because the reference writes template literals: `Session renamed to:` (R17 and its surface row), `Conversation exported to`, `Couldn't export conversation`, `Error: Session ID <id> is already in use.` and `No conversation found with session ID:`. Fixed: each quote is now the text inside the template literal, found as written.
2. **R9 evidence was weak.** `_m="Failed to resume session"` is a generic resume failure, not the torn-record recovery. Fixed: `chunk-nts0thhf.js: "var RO="No response requested.""`, the synthetic reply that the register part says takes the torn reply's place.
3. **R10 described Ryuzi, not the reference, and its evidence was the project-key function.** The register part records that the reference has no lock and appends both writers as sibling branches; the row read as if the reference refused the second writer. Fixed: the capability states both sides (the reference's sibling branches and the `last-prompt` record the next `--continue` follows, and Ryuzi's single writer under ADR 0010), and the evidence is `chunk-apeq4vjx.js: "push({type:"last-prompt",...this.currentSessionLastPrompt"`.
4. **R11 evidence was weak.** It reused R9's generic quote. Fixed: `chunk-ct0ywn12.js: "Cumulative like modelUsage: read the latest result rather than summing across results"`.
5. **R13's proof did not compare the reference.** `print_refuses_unbound_legacy_and_shell_history_before_dispatch` pins Ryuzi's refusal of a history bound to no Provider; it does not compare `tests/fixtures/sessions/print-reopen-shell-session.json`. Fixed: R13 is `measured` with the fixture as proof, and the gap names what the test pins.
6. **The file checkpointing switches belong to F08 (D4).** F08's scope column names checkpoints, so by the run's rule the switches (`fileCheckpointingEnabled`, `CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING`, `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING`) are F08's; the F08 draft already owns them as its R45. Fixed: R23 now owns only the choices a rewind offers (code choices only when snapshots exist, the conversation alone otherwise; `chunk-7efwbsvy.js`), with proof `rewind_both_restores_the_files_and_branches` and `rewind_summarize_from_middle` (no edits, conversation choices only); the three surface rows are removed, D4 and "Ownership in this family" say why, and the completeness counts are 4 setting keys and 29 variables. `/fork` and `/rewind` stay F06's: F06's column names fork and rewind.
7. **R31 sits behind a vendor flag that defaults off.** The return notice reads its two thresholds only when `tengu_gleaming_fair_reuse` is on. The flag service's environment override, `CLAUDE_INTERNAL_FC_OVERRIDES`, has a reader (`readEnvironmentOverrides`) that no module calls, and no option or setting turns the flag on. Fixed under the run's vendor-flag rule: R31 is `Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D46)`, its ledger row is removed, and D13 records the call. Its two variables keep R31 as their owning row.
8. **R39 evidence was weak.** `permissionMode:g,isBypassPermissionsModeAvailable:_` is a screen helper's parameter list. Fixed: `chunk-apeq4vjx.js: "z.push({type:"permission-mode",permissionMode:Q,sessionId:_})"`, the record a Session writes so that a reopen restores its mode.
9. **Two `session` options were not accounted for.** `--session-tunnel` and `--remote-control-session-name-prefix` were in neither the rows nor "Not reached". Fixed: "Not reached" names them with their families (F11, F14).
10. **An old ticket id in `spec.md`.** "Notes on rows" named an old ticket id, which `make docs-check` check 6 refuses outside the register part. Fixed: the note names the migration inventory instead.

No other row changed its scope or its owner.

## Boundary items

| Item | Left to | Why |
|---|---|---|
| `fileCheckpointingEnabled`, `CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING`, `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING` | F08 | F08's scope names checkpoints; the F08 draft owns them as R45 |
| `/copy` | F13 | local terminal and clipboard integration |
| `/background`, `/stop`, `/tasks`, `--parent-session-id` | F12 | background Sessions and their commands; teams |
| `/session`, `--remote-control-session-name-prefix` | F14 | remotely owned Sessions |
| `--session-tunnel` | F11 | an MCP transport option |
| `/fork` | F06 (kept) | F06's column names fork; F12's names background Sessions. The orchestrator's comparison of the fifteen surface lists should confirm that F12 does not also list it |
| R39 (the permission mode a reopen restores) | F06 (kept) | F06's column names resume, F08's permission modes; the F08 draft does not claim it |
