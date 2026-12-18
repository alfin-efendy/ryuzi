# Verification: F10 Extensions and hooks

The second agent's check of the draft (R10 of the docs-restructure-parity-audit spec), on 2026-12-18. The agent started with a fresh context. It read this folder, the reference (the `modules/` folder of the reference build 2.1.337, searched, never run) and the code of the repository, and only then the first author's report. It checked first the rows that report named as weakest: R5, R9, R35, R55 and R58.

## Method

- Every reference evidence quote of `spec.md` and `research/surface.md` (419 quotes in the draft) was searched as fixed text in the chunk it names, and its words counted: none was missing or longer than 15 words.
- Every proof of `ledger.md` was looked up as a `fn` in its file (93 distinct tests): all exist.
- Each of the 80 fixtures under `tests/fixtures/extensions/` was searched for in `apps/cli/src/` and `crates/ryuzi-engine/src/` and `apps/cli/tests/`, by file name, by stem and through the format strings that build a fixture path (`recording(name)` in `apps/cli/src/adapters/input/tui/tests/hooks.rs` and `fixture(name)` in `apps/cli/tests/tool_loop.rs`).
- Each cited test of the checked rows was read far enough to see what it compares: the fixture it loads, the recorded values it writes out, or only Ryuzi's own behaviour.
- The surface list was compared with the run's list of items in two lists (`run/surface-duplicates.tsv`) and with the surface lists of F01 to F09 on the integration tip and the drafts of F11 to F15 (`git show`).

## Rows checked

30 requirement rows, and the evidence quotes of the whole surface list.

| Row | Checked against | Result |
|---|---|---|
| R1 | `apps/cli/tests/print/hooks.rs::settings_option_is_unsupported_and_starts_no_hook`; `crates/ryuzi-engine/src/application/hooks.rs`: no managed source | matches |
| R2 | `apps/cli/tests/print/hooks.rs` timeout and missing-command tests; ADR 0046, "A timed-out hook": the process tree is a stated deviation | matches |
| R4 | `apps/cli/tests/print/post_tool.rs` matcher tests; ADR 0067: the notice is a stated deviation | matches |
| R5 | `apps/cli/tests/print/pre_tool.rs`: `hk` loads `user-tool-hook-inputs-and-matchers-print.json`, `rule` loads `pretooluse-decision-vs-deny-and-ask-rules-print.json`; `replacement_denied` and `invalid_replacement` | mismatch 1 |
| R9 | `tests/fixtures/extensions/session-start-resume-and-continue-print.json`; `apps/cli/tests/print/hooks.rs::print_hook_startup_resume_and_continue`; `crates/ryuzi-engine/src/adapters/output/hooks.rs` (source `startup` only) | mismatch 2 |
| R10 | `crates/ryuzi-engine/src/application/hooks.rs`: the `Hook` enum has no SessionEnd; `crates/ryuzi-engine/src/adapters/output/settings/hooks.rs` only names the event | matches |
| R11 | `apps/cli/tests/print/stop.rs` loads `stop-hook-print.json`; `RYUZI_STOP_HOOK_BLOCK_CAP` in `apps/cli/src/adapters/input/print.rs` (ADR 0046 renaming) | matches |
| R12 | `apps/cli/tests/print/stop.rs::h2_subagent_stop` compares the Stop run of `subagent-stop-and-stop-print.json` only | matches |
| R13 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: no PreCompact or PostCompact run; `precompact-hook-120x40.json` used by no test | matches |
| R14 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: no Notification, PermissionRequest or PermissionDenied run | matches |
| R26 | `apps/cli/src/adapters/input/tui/shell.rs`: the shell reads hooks for `/hooks` only | matches |
| R27 | `crates/ryuzi-engine/src/adapters/output/hooks.rs`: `disableAllHooks` read; `apps/cli/src/` and `crates/ryuzi-engine/src/`: no status line command | matches |
| R28 | `apps/cli/src/adapters/input/tui/tests/hooks.rs`: `project` loads `project-hooks-and-command-detail-120x40.json`, the navigation test loads `hooks-panel-120x40.json` | matches |
| R33 | `apps/cli/tests/tool_loop.rs`: `recorded` replays `skill-tool-print.json`; `crates/ryuzi-engine/src/adapters/output/settings.rs`: the two listing keys only in the list of known keys | matches |
| R34 | `apps/cli/src/adapters/input/print.rs`: a slash prompt in print mode is handled for `/add-dir` only | matches |
| R35 | `apps/cli/tests/tool_loop.rs`: `sk_allowed_tools` and `sk_disabled` replay `skill-tool-print.json`, `pm_skill_print` loads `skill-allowed-tools-print.json`, `skill_switch_and_deny` loads `skill-front-matter-120x40.json` | mismatch 3 |
| R40 | `apps/cli/src/adapters/input/tui/tests/skill_panel.rs` loads `skills-panel-120x40.json`; `skillOverrides` only in the list of known keys | matches |
| R43 | evidence quotes; the run's ownership ruling | mismatch 4 |
| R46 | `apps/cli/tests/plugins.rs` loads `plugin-dir-print.json` and `plugin-dir-manifest-errors-print.json`; `apps/cli/src/adapters/input/cli/hidden.rs` | mismatch 5 |
| R48 | `apps/cli/tests/plugins.rs::invalid_manifests_contribute_nothing` | matches |
| R49 | `apps/cli/tests/print/hooks.rs::exec_plugin_events`; `apps/cli/src/` and `crates/ryuzi-engine/src/`: no `CLAUDE_CODE_SKIP_PLUGIN_*` name | matches |
| R54 | `apps/cli/tests/plugins.rs` enabled-plugin tests; `enabled-plugins-installed-records-print.json` used by no test | matches |
| R55 | `apps/cli/tests/plugins.rs::marketplace_add_refuses_the_names_the_schema_refuses` against `plugin-marketplace-schema-print.json` | mismatch 6 |
| R58 | `apps/cli/tests/plugins.rs::an_install_refuses_an_entry_outside_the_marketplace` against `plugin-install-entry-refusals-print.json` | mismatch 7 |
| R66 | `apps/cli/tests/terminal_plugin_panel.rs` loads `plugin-panel-offline-120x40.json` | matches |
| R68 | the run's ownership ruling | mismatch 8 |
| R70 | the run's ownership ruling | mismatch 9 |
| R71 | the run's ownership ruling | mismatch 10 |
| R72 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: `outputStyle` only in the list of known keys | matches |
| R73 | `apps/cli/tests/tool_loop/agent.rs::plugin_agents_are_no_types`; `apps/cli/tests/terminal_discovery.rs::hidden_hosted_and_color_commands` (it pins `/agents`); the run's ownership ruling | mismatch 11 |

## Mismatches and fixes

1. **R5 proof.** `updatedInput` is tested (`replacement_denied`, `invalid_replacement`), but the ledger cited neither, and the gap read as if nothing pinned it. Fixed: both tests are added to the proof, and the gap says that they are Ryuzi's own cases, not the `h2-updated-input` case of `pretooluse-allow-and-updated-input-print.json`.
2. **R9 proof.** `print_hook_startup_resume_and_continue` was cited as proof, but it pins the opposite of the reference: the fixture `session-start-resume-and-continue-print.json` records a SessionStart run with source `resume` on `--resume` and on `--continue`, and the test asserts that only the first run starts a SessionStart hook. `crates/ryuzi-engine/src/adapters/output/hooks.rs` writes source `startup` only. Fixed: the test leaves the proof and is named in the gap, which now states the missing `resume` runs. The state stays `partial`.
3. **R35 proof.** `sk_disabled` (`disable-model-invocation`) and `pm_skill_print` (the fixture `skill-allowed-tools-print.json`) compare front matter keys of this row and were not cited. Fixed: both are added.
4. **R43 scope.** `disableDirectMcpSkills` is listed by F11 too; the run's ruling gives it to F11. Fixed: R43 keeps the policy skills only, and the second quote and the surface row are removed.
5. **R46 gap.** `--plugin-dir-no-mcp` is not unread: it is parsed with the hidden root options and then loads nothing. Fixed: the gap says so.
6. **R55 gap.** The schema test compares four of the 18 cases of `plugin-marketplace-schema-print.json` by value without loading the file, and five more marketplace fixtures of this row are used by no test and were not named. Fixed: the gap names the four cases and the five fixtures.
7. **R58 gap.** The entry test compares four of the six cases of `plugin-install-entry-refusals-print.json` by value; four more install fixtures are used by no test and were not named. Fixed: the gap names the two cases left and the fixtures.
8. **R68 scope.** `allowedChannelPlugins` goes to F11 by the run's ruling. Fixed: removed from R68 and from the surface list.
9. **R70 scope.** `syncClaudeAiPlugins`, `syncClaudeAiSkills`, `/cloud-plugins` and the three `CLAUDE_CODE_CCR_*` names go to F14 by the run's ruling. Fixed: removed from the surface list, and R70's evidence now quotes the sync and forwarding variables that stay with it.
10. **R71 scope.** The three `CLAUDE_CODE_DESKTOP_*` names go to F13 by the run's ruling. Fixed: removed from the surface list and from R71's text.
11. **R73 scope.** `/agents` goes to F12 by the run's ruling, while the agent file's front matter keys and the hook events of sub-agents stay F10's. Fixed: R73 drops `/agents` and its quote and names the front matter keys, its ledger proof drops `hidden_hosted_and_color_commands`, D5 and D10 are rewritten, and D12 records the moves. The surface list's completeness statement gives the new counts: 7 slash commands, 23 settings keys, 53 environment variables, 282 items.

No other row changed its scope or its state.

## Boundary items

The family was checked against the run's ownership rules and its ruling of 2026-12-18 02:50, with the integration tip merged (product-parity D45 and D46 included).

- **Moved by the ruling:** `CLAUDE_CODE_CCR_EARLY_PLUGINS_SYNC`, `CLAUDE_CODE_CCR_EARLY_SKILLS_SYNC`, `CLAUDE_CODE_CCR_ONE_PLUGIN_LOAD_PER_RELOAD`, `syncClaudeAiPlugins`, `syncClaudeAiSkills` and `/cloud-plugins` to F14; `CLAUDE_CODE_DESKTOP_PLUGIN_INSTALL_FRAMES`, `CLAUDE_CODE_DESKTOP_SKILLS_PLUGIN_DIR` and `CLAUDE_CODE_DESKTOP_SKILL_SWITCHES` to F13; `allowedChannelPlugins` and `disableDirectMcpSkills` to F11; `/agents` to F12. Each is in that family's list.
- **Kept by F10 under the ruling:** SubagentStart and SubagentStop (R12) and the front matter keys of agent files (R73). The F12 draft lists no hook event.
- **`--bare`.** In no surface list. Should own it: F01, by the run's rule.
- **`worktree-hook`** (hidden subcommand that runs the WorktreeCreate and WorktreeRemove hooks for the vendor's desktop app). In no surface list. Should own it: F13 (desktop host).
- **`CLAUDE_CODE_SKILL_PROPOSALS`.** In no surface list; `propose_skills` is in the F14 draft. Should own it: F14.
- **The plugin manifest members `mcpServers` and `workflows`.** In no surface list. Should own them: F11 and F12.
- **`remote-control-only-plugins`**: in the F14 draft. **`agents --plugin-dir`**: in the F12 draft. **`CLAUDE_CODE_COORDINATOR_SKILL_GUIDANCE`**: in the F12 draft. **`DISABLE_BRIEF_MODE_STOP_HOOK`**: in F08's list (the draft named F02; D7 now names F08). **`CLAUDE_CODE_RESUME_SESSIONSTART_HOOKS_WAIT_MS`**: in F06's list. **The `SELF_HOSTED_RUNNER_*` hook variables**: in the F14 draft. **`channelsEnabled`**: in the F11 draft. **`agent`**, **`subagentStatusLine`**, **`allowManagedHooksOnly`** and **`strictPluginOnlyCustomization`**: in the lists of F12 (draft), F02, F09 and F09.
- **Left with F10 though F14 may claim them:** the `CLAUDE_CODE_SYNC_*` variables, `CLAUDE_CODE_DISABLE_HOOK_FORWARDING`, `CLAUDE_CODE_DISABLE_PLUGIN_FORWARDING` and `plugin marketplace add --claudeai` (R70, deferred). The ruling did not name them and no other list holds them.
