# Verification: F07 Context and memory

The second agent's check of [spec.md](../spec.md), its [ledger](../ledger.md) and the [surface list](surface.md) (R10 of the docs-restructure-parity-audit spec), done on 2026-12-18 with a fresh context. The check read the family folder, the `modules/` folder of the reference build 2.1.337, the fixtures and the code, and read the first author's notes only after its own pass. The reference binary was not run.

## Method

- Every reference quote of spec.md and surface.md was searched as a fixed string in its chunk. All were found. Five quote a template literal with `'` in place of the reference's backtick (R3, R12, R21, and the surface rows `Compacted while idle, before the prompt cache expired` and `Conversation compacted`), because a backtick cannot stand inside the cell's quote; the text is otherwise exact.
- Every test function that the ledger names was found in its file, and its body was read for what it compares. Most compare the request with values written into the test from the fixture, not by loading the fixture file; that counts as a comparison when the values and the case match the fixture's.
- Every `tests/fixtures/` proof was opened for the case its row claims.
- The code was searched for each behaviour that an `unmeasured` or `measured` row says Ryuzi lacks.
- The slash commands of the family were read for `isEnabled` (product-parity/D46).
- The surface lists of the other drafts (the draft branches named rewrite-specs--08 to --15) were read, read-only, for the boundary items.

## Rows checked

31 rows: the rows the first author named as weakest first (R6, R21, R32, R33, R37, R42), then the others.

| Row | Checked against | Result |
|---|---|---|
| R1 | chunk-apeq4vjx.js file list; `apps/cli/tests/context.rs::instruction_files_follow_the_comparators_layouts` and `ancestor_local_and_user_sources_load_in_the_comparators_order` | match |
| R2 | `apps/cli/tests/context.rs::imports_and_rules_follow_the_comparators_rules` (rules folder, order in one directory) and `a_read_attaches_a_child_folders_agents_md_and_a_matching_scoped_rule` (scoped rule after a read) | match |
| R3 | `apps/cli/tests/context.rs::import_paths_code_and_cycles_follow_the_comparator`, `imports_and_rules_follow_the_comparators_rules` (depth 4, silent drops) | match |
| R4 | chunk-hazx8h7g.js dialog title; the three `apps/cli/tests/terminal_context.rs` dialog tests (pseudo-console lane, `#[ignore]` in the default run) | match; state `partial` is right |
| R5 | `apps/cli/tests/context.rs::a_read_attaches_a_child_folders_agents_md_and_a_matching_scoped_rule`; `apps/cli/tests/terminal_context.rs::the_shell_sends_the_context_and_draws_a_loaded_row_after_a_read` asserts the `Loaded child\AGENTS.md` row | match; `partial` is right (Edit, Write, Grep and Glob uncompared) |
| R6 | both instruction tests set `RYUZI_DISABLE_AGENTS_MDS=1`; only the second has user and local sources | mismatch 1 |
| R7 | `crates/ryuzi-engine/src/adapters/output/instructions.rs` reads `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD`; `--instruction-dirs` is only in `apps/cli/src/adapters/input/cli/hidden.rs` | match |
| R11 | `apps/cli/tests/context.rs::each_workspace_sends_only_its_own_context` | match |
| R12 | `apps/cli/tests/context.rs::the_system_field_has_three_blocks_and_the_options_join_as_measured`: three blocks, markers on the second and third, identity switch | match |
| R13 | same test, the replace cases and their join | match |
| R14 | same test, the append cases | match |
| R15 | same test: missing files give exit 1, empty stdout, no request; directory, empty value, CRLF and BOM uncompared | match; `partial` is right. The exit status is F01's: cite added (mismatch 6) |
| R18 | `--append-subagent-system-prompt` only in `apps/cli/src/adapters/input/cli/hidden.rs` | match; print mode is F01's: cite added (mismatch 6) |
| R20 | `apps/cli/tests/context.rs::the_environment_names_the_repository_and_added_directories` and the two `add_dir` tests | match |
| R21 | same first test: branch `master`, main `main`, git user, status `?? untracked.txt`, a 7-character hash and subject; no block outside a repository | match |
| R22 | the cited `tests/fixtures/sessions/print-resume.json` holds no `# Environment update`; `tests/fixtures/sessions/print-reopen-environment-update.json` records it; no Ryuzi code sends it | mismatch 2 |
| R23 | `apps/cli/tests/context.rs::the_prompt_source_does_not_move_the_reminders` | match; prompt sources are F01's options: cite added (mismatch 6) |
| R24 | `apps/cli/tests/context.rs::a_mentioned_file_is_attached_as_a_read` and the `apps/cli/tests/terminal_discovery.rs` mention tests | match |
| R28 | `apps/cli/tests/context.rs::cache_markers_and_fork_history_survive_resume_fork_and_continue` loads `tests/fixtures/context/cache-fork-print.json` | match; `partial` is right |
| R29 | `tests/fixtures/context/cache-family-switches-print.json` names the per-family switches; no `PROMPT_CACHING` name in `apps/cli/src/` and `crates/ryuzi-engine/src/` | match |
| R31 | `tests/fixtures/context/resume-model-attribution-print.json` records the notice; no test names it | match |
| R32 | `apps/cli/tests/terminal_compaction.rs::memory_lists_only_loaded_sources_and_closes_without_dispatch` asserts the instruction rows, `Closed memory` and no request | match; `partial` is right |
| R33 | `tests/fixtures/context/memory-panel-empty-120x40.json` runs with an editor stand-in in `EDITOR` and `VISUAL`; ADR 0055: "No editing" | match. Note of 2026-12-18, after this check: ADR 0077 amended the basis, so R33 follows the comparator and deviates under ADR 0026 alone (spec D13) |
| R34 | `apps/cli/tests/terminal_compaction.rs::context_counts_only_loaded_files_without_entering_a_turn` asserts `count_tokens` requests only | match |
| R35 | `apps/cli/tests/terminal_compaction.rs::compact_changes_future_requests_and_survives_a_restart` | match |
| R37 | ADR 0055 says "Ryuzi reserves no automatic compaction buffer" about the `/context` grid; it does not rule automatic compaction out | mismatch 3 |
| R38 | ADR 0055 replaces the `Auto-compact window` row of `/context` (R34), not `/autocompact` or `--autocompact` | mismatch 3 |
| R42 | the two fixtures record only where the auto-memory folder is made; ADR 0055: "No editing, folder opening or automatic memory service is offered" | match; `measured` is honest about its narrow fixture. Note of 2026-12-18, after this check: ADR 0077 amended the basis, so R42 no longer deviates, and its state is now `unmeasured`, with the two fixtures kept as a note in its gap |
| R43 | chunk-apeq4vjx.js: `pause-memory` is registered with `isEnabled:()=>!1` | mismatch 4 |
| R46 | `crates/ryuzi-engine/src/domain/command.rs` lists `init` as a prompt command with no prompt body | match |
| (new) | F09's draft gives the environment update after a granted folder to F07, and F07's draft gave it to F09 | mismatch 5 |

## Mismatches and fixes

1. **R6's proof.** The only cited test turns the switch on in a workspace with a project file alone, so it does not show that user and local sources go too. Fix: `apps/cli/tests/context.rs::ancestor_local_and_user_sources_load_in_the_comparators_order` added to the proof; its negative case has a user file and `AGENTS.local.md`.
2. **R22's fixture.** `tests/fixtures/sessions/print-resume.json` does not hold the update; ADR 0048 says that fixture recorded only that a note is sent. Fix: the proof is `tests/fixtures/sessions/print-reopen-environment-update.json`, which records the text and its place. The state stays `measured`.
3. **R37 and R38 deviations.** Neither row is narrowed by ADR 0055. Fix: both are plain `in`; D4 lists R32, R33, R34, R42 and R44; R37's gap no longer cites the ADR; "Current state" and "Behaviour" no longer say ADR 0055 rules automatic compaction out. Note of 2026-12-18, after this check: ADR 0077 amended the basis of D4, so R33, R42 and R44 no longer deviate under ADR 0055; R32 keeps the deviation for the documentation link alone (D14), and R34 for the `Reference window` row.
4. **R43 is disabled in the reference.** Fix: withdrawn as `not-copied: not applicable` under product-parity/D23 (D46), its ledger row removed, decision D12 added. The surface row stays, pointing to the withdrawn row.
5. **The environment update after a granted folder was on no list.** The specific-scope rule of the run gives the environment information to F07 and only added directories to F09. Fix: new row R48 (`partial`: two tests in `crates/ryuzi-engine/src/application/tools.rs` and `crates/ryuzi-engine/src/application/tools/turn_loop.rs` and `crates/ryuzi-engine/src/application/tools/turn_loop.rs` compare the update's text and when it is sent; the cache marker and the later plain string of `tests/fixtures/authorization/grant-update-request-120x40.json` are uncompared), its surface item `Additional working directories added:`, decision D11, and the note on the rows rewritten.
6. **Root options and records of F01.** Where an F07 row uses an F01 option or the exit status, it now cites the F01 row: R15 (f01/R11), R18 and R31 (f01/R12), R23 (f01/R12, f01/R23), R25 (f01/R23). `--bare` moves from F04 to F01 (D2, "Ownership in this family", the completeness note on `CLAUDE_CODE_SIMPLE`).

## Boundary items

Items that F07 leaves to another family, with the family that should own them.

| Item | Owner | Note |
|---|---|---|
| `--bare` | F01 | A root option (run ruling). F01's approved surface list does not list it, F09's draft leaves it to F10, and F07's draft left it to F04: on no list today. |
| `CLAUDE_CODE_SIMPLE` | F01 | Set by `--bare`. |
| `totalTokensReminder`, `CLAUDE_CODE_TOTAL_TOKENS_REMINDER`, `CLAUDE_CODE_TOTAL_TOKENS_REMINDER_AFTER_USER_TURN`, `CLAUDE_CODE_TOTAL_TOKENS_REMINDER_BUDGET` | F05 | Turn limits and budgets; F05's draft lists the reminder. |
| `Read`, `Grep`, `Glob`, `ToolSearch`, their input keys and their results (the register's tool rows and their `tests/fixtures/context/` files) | F08 | The built-in tools; F08's draft lists all four. |
| The memory store tools | F08 | Tools. |
| `attribution`, `includeCoAuthoredBy` | F08 | Commits and pull requests. |
| `respectGitignore`, `fileSuggestion` | F03 | The mention selector. |
| `CLAUDE_CODE_DISABLE_1M_CONTEXT` | F04 | Model selection. |
| `PreCompact`, `PostCompact`, `InstructionsLoaded` | F10 | Hook events. |
| `system/compact_boundary`, `instruction_size_warning`, `memory_recall`, `memory_saved`, `file_attachments_missing`, `file_snapshot` | F01 | Records (f01/R35). |
| `command:compact`, the `attachments:*` actions | F02 | Keybinding actions. |
| `get_context_usage`, `get_memory_dialog` | F11 | Control subtypes. |
| The grant of a folder at a permission prompt, `--add-dir` | F09 | Added directories; F07 keeps the update the grant sends (R48). |
| The 38 filtered env-var names of the completeness statement | as listed there | A reading, not checked against every draft. |

Overlap left to the orchestrator: F05's draft (R41) also lists `promptCacheTtl`, `CLAUDE_CODE_PROMPT_CACHE_TTL`, `CLAUDE_CODE_MESSAGES_PROMPT_CACHE_TTL`, the six `DISABLE_PROMPT_CACHING*` names and the three cache lifetime variables, which F07 holds in R28 to R30. Neither scope column names the prompt cache. F07 keeps them (D9) until the comparison of the fifteen lists.
