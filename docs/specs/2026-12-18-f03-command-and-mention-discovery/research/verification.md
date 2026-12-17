# Verification: F03 Command and mention discovery

The second agent's check of the draft (R10 of the docs-restructure-parity-audit spec), on 2026-12-18. The agent started with a fresh context and read only this folder, the reference (the `modules/` folder of the reference build 2.1.337, searched, never run) and the code of the repository before it read the first author's report. It then merged the integration tip (already up to date: it holds product-parity D45 and D46 and the approved F01 spec) and applied the run's ownership rules for the family verifiers.

## Method

- Every reference evidence quote of `spec.md` and `research/surface.md` was searched as fixed text in the chunk it names. All were found, the new quotes too.
- Every proof of `ledger.md` was looked up as a `fn` in its file, or as a file of `tests/fixtures/`. For each test the agent read whether it loads the fixture it names, replays the fixture's steps against expectations written by hand, or only tests the behaviour without a fixture.
- Every fixture a gap names as "not compared" was searched for in `apps/cli/tests/` and `apps/cli/src/` and `crates/ryuzi-engine/src/`, including the names built at run time (`format!("discovery/...-{name}.json")`).
- The aliases of the built-in command descriptors were read again, each with its `isEnabled` (product-parity/D46).
- The other families' drafts (the branches docs/rewrite-specs--08 and later, and the F09 spec merged on the integration branch) were searched, read-only, for this family's items and for items this family might own.

## Rows checked

27 requirement rows, the alias rows of the surface list, and two surface items in question.

| Row | Checked against | Result |
|---|---|---|
| R1 | `apps/cli/tests/terminal_discovery.rs::the_command_menu_in_the_fullscreen_renderer` (hand-written rows from `slash-menu-120x40.json` and `-80x24.json`); `composer.rs::wiring_menu_and_help_list_both_local_commands` loads `argument-hints-and-tie-order-120x40.json` and compares the menu order | mismatch 3 |
| R2 | `apps/cli/tests/terminal_discovery.rs::narrow` | mismatch 4 |
| R3 | `chunk-7efwbsvy.js`; `composer.rs::wiring_led_filters_replay_the_selected_row_and_menu` loads `no-match-row-and-unled-filters-120x40.json` | mismatch 5 and 12 |
| R4 | `composer.rs::color_argument_rows_narrow_to_the_typed_prefix` loads `argument-rows-and-hidden-commands-120x40.json` (steps cq1, cq2); the `/config`, `/mcp`, `/model`, `/plugin` and `/tui` steps are not read by any test | mismatch 6 |
| R5 | `alias-tab-capitals-and-wide-notices-120x40.json` is named by no test | matches |
| R6 | `apps/cli/tests/terminal_discovery.rs::menu_keys` replays PageUp, PageDown, Backspace and Esc at 120x40 and 80x24 | matches |
| R7 | `slash-args-masking-and-history-120x40.json` and `notice-exact-wrap-120x40.json` are named by no test | matches |
| R8 | `chunk-7ret7g8y.js`; `composer.rs::unknown_commands_and_a_lone_slash_leave_a_notice` asserts the row and that only a history line and a transcript row result | matches |
| R9 | the four proofs exist and test the hidden and off-for-setup names | matches |
| R10 | `apps/cli/tests/terminal_discovery.rs` launches with `--disable-slash-commands` (`unavailable-commands.json`); the unit test uses an empty catalog | matches |
| R11 | `apps/cli/tests/terminal_skill_reload.rs::a_selected_plugin_prompt_is_refused_after_the_plugin_is_disabled` disables the plugin between the listing and Enter and asserts no request | matches |
| R12 | `contributed_commands_in_the_default_renderer` replays launch 2 of `contributed-commands-120x40.json` and `-80x24.json`; `skills-120x40.json` is read only by the `/skills` panel tests | mismatch 7 |
| R13 | `crates/ryuzi-engine/src/domain/command.rs::a_user_command_hides_the_project_command_of_its_name` | matches |
| R14 | `chunk-vat4xdyc.js`; `descriptions-yaml-120x40.json` is named by no test | mismatch 12 |
| R15 | `plugin-contributions-120x40.json` is named only in a doc comment of `crates/ryuzi-engine/src/domain/command.rs` | matches |
| R16 | `chunk-7efwbsvy.js`; `apps/cli/src/` and `crates/ryuzi-engine/src/` builds no `/mcp__` menu entry; `apps/cli/tests/terminal_mcp.rs` uses the fixture for the trust dialog only | matches; evidence sharpened (12) |
| R17 | `apps/cli/src/adapters/input/tui/tests/help.rs`: `fullscreen` replays `filter-and-help.json` | matches |
| R18 | `help.rs` tests `classic_general`, `classic_commands`, `classic_custom` and `classic_close` replay launch 2 (panels) of `classic-renderer-panels-80x24.json` | mismatch 8 |
| R19 | `transcript-under-open-list-120x40.json` is named by no test | matches |
| R20 | `apps/cli/tests/terminal_discovery.rs` module note and its tests: "has no agents yet (M6): its lists are the fixtures' without those rows" | mismatch 9 |
| R21 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: `.ignore`, `.rgignore` and `respectGitignore` are read nowhere but the settings key list | matches |
| R22 | `folder_suggestions_from_the_mention_list` loads `mention-folder-insert-{120x40,80x24}.json`; `mention_keys` replays `mention-keys-{size}` at both sizes | mismatch 10 |
| R23 | `mention-word-rule-120x40.json` and `-git-` are named by no test | matches |
| R24 | `chunk-7efwbsvy.js`: the quoting of a path with a space | matches; evidence sharpened (12) |
| R25 | `agent_rows_in_the_mention_list`: "Built-in agent rows wait for M6" | mismatch 9 |
| R26 | `apps/cli/src/` and `crates/ryuzi-engine/src/` lists no resource in the @ list | matches |
| R28 (draft) | the F02 draft's R52 | mismatch 2 |
| aliases | `isEnabled` of each of the 21 aliased descriptors in `chunk-apeq4vjx.js` and the other chunks | mismatch 1 |
| `CLAUDE_CODE_USE_NATIVE_FILE_SEARCH` | `chunk-gw03y702.js` and the F08 draft | mismatch 11 |

## Mismatches and fixes

1. **Aliases of disabled commands (product-parity/D46).** `/wellbeing` (`aliases:["breaks","break-reminder","downtime"]`) and `/pause-memory` (`aliases:["memory-pause","toggle-memory"]`) are registered with `isEnabled:()=>!1`, so no user or script reaches their aliases. Fixed: a new row R28, `Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23)`, owns the five aliases in the surface list. The ownership section and the completeness statement name it.
2. **`emojiCompletionEnabled` in two families.** The F02 draft lists it under its R52, and this draft under R28. The subjects of F02 (the composer and the draft) and F03 (the menu and the @ selector) both name the typeahead. Neither scope names emoji more specifically, so the first family in order takes it (product-parity/D24). Fixed: the draft's R28, its ledger row and its surface row are removed, D5 now gives the typeahead to F02, and Out of scope says so. The id R28 now holds the withdrawn aliases of mismatch 1.
3. **R1 proof.** `wiring_menu_and_help_list_both_local_commands` compares the menu's order with a recording and was not cited. Fixed: added to the proof.
4. **R2 gap.** It said `menu-and-mention-list-60x20.json` is not compared, while 70x24 was not named. `narrow` replays the steps of all three sizes, but with Ryuzi's own command list and column, not with the recorded rows. Fixed: the gap says this for the three sizes.
5. **R3 gap and proof.** `wiring_led_filters_replay_the_selected_row_and_menu` compares two led filters (`/setup`, `/mode-s`) of the last launch of `no-match-row-and-unled-filters-120x40.json`. Fixed: added to the proof, and the gap now names what is still not compared (the tie order, the no-match row and the unled filters).
6. **R4 proof.** `color_argument_rows_narrow_to_the_typed_prefix` compares two steps of the argument rows fixture and was not cited. Fixed: added to the proof. The gap is unchanged.
7. **R12 gap.** It said `contributed-commands-80x24.json` is not compared. Its menu launch is replayed at 80x24 by the cited test. Its launches that type and run `/help`, `/simplify` and `/probe-dup` are not. Fixed: the gap says so.
8. **R18 gap and proof.** It said the panels of `classic-renderer-panels-80x24.json` are not compared. `classic_general`, `classic_commands`, `classic_custom` and `classic_close` compare its panels launch. Its submissions launch is not compared. Fixed: `classic_commands` and `classic_custom` are added to the proof, and the gap names only the submissions launch.
9. **R20 state, and the R25 gap.** R20 was `delivered`, but every @ list test compares the recorded lists without the built-in agent rows, because Ryuzi has no built-in agents yet. Fixed: R20 is `partial` with that gap (F12 delivers the agents). R25's gap now names the built-in agent rows beside the plugin agents.
10. **R22 gap.** It said `mention-keys-80x24.json` and `mention-folder-insert-80x24.json` are not compared. The second is loaded by `folder_suggestions_from_the_mention_list` (`format!("discovery/mention-folder-insert-{name}.json")`). The first is replayed at 80x24 by `mention_keys`, without the built-in agent rows. Fixed: the gap names the two git folder fixtures, which no test reads, and the masked agent rows.
11. **`CLAUDE_CODE_USE_NATIVE_FILE_SEARCH`.** The draft left it unowned. Its name occurs only in the registry of `chunk-gw03y702.js` (a boolean), so its reader cannot be traced. The F08 draft takes it as a search tool's variable, and the run's rule gives the built-in tools to F08. Fixed: "Not reached" leaves it to F08.
12. **Generic evidence quotes.** R3, R14, R16 and R24 cited a quote that names a nearby string rather than the behaviour. Fixed: R3 adds `return[U.name,z,...U.aliases??[]` (the filter's keys: name, label, aliases), R14 cites `Failed to parse YAML frontmatter${p}: ${m}` (`chunk-vat4xdyc.js`), R16 adds `U.isMcp?cg(Ls(U)," (MCP)"):Ls(U)`, and R24 adds `function JRe(h,U){if(h.includes(" "))` (the quoting of a spaced path). R12, R13, R18 and R19 keep their quote beside the register section that holds the measurement. Their labels, clash rules, list size and drawing order are built at run time from short minified names, and the agent found no literal that names them.
13. **Branch name as a path.** `spec.md` and `ledger.md` wrote the integration branch's name in code quotes, which `make docs-check` check 4 reads as a missing path. Fixed: the branch name is written as plain text.

The migration file `migration\f03.md` (outside the repository) now maps the inventory row of the discovery measurements to f03/R1 to f03/R27, because R28 is a withdrawn row.

## Checked and kept

- **D45.** F03 has no subcommand option. The aliases of the in-app `/plugin` subcommands (`init`/`new`, `install`/`i`, `uninstall`/`remove`/`rm`, `prune`/`autoremove`, `marketplace remove`/`rm`) are subcommand usage of `/plugin` and stay with F10. They are not built-in command aliases.
- **The alias count.** The 29 quoted command aliases of the built-in descriptors are all in the surface list: 24 owned by R5 and 5 by R28. The bundled prompt commands' aliases (`checkup`, `routines`, `setup-cowork`, `ship`, `ship:steward`, and those passed through a variable) stay with their commands, as "Not reached" says.
- **Tests that replay rather than load.** Several pseudo-console tests (`narrow`, `menu_keys`, `mention_keys`, `contributed_commands`, `the_command_menu_in_the_fullscreen_renderer`) play a fixture's steps against rows written by hand from it, with deviations that their comments state (Ryuzi's column, no bundled skills, no built-in agents). The ledger cites them as proof, and its gaps name the deviations. All of them are `#[ignore]` and run in the pseudo-console lane.

## Boundary items

Items this family leaves to another family, for the orchestrator's comparison of the fifteen surface lists:

| Item | Should own it | Why |
|---|---|---|
| `emojiCompletionEnabled` and the emoji typeahead | F02 (its draft's R52) | both subjects name it; F02 comes first in family order (mismatch 2) |
| `CLAUDE_CODE_USE_NATIVE_FILE_SEARCH` | F08 (its draft's R15) | a built-in search tool's variable by the run's rule; its reader cannot be traced (mismatch 11) |
| `CLAUDE_CODE_DISABLE_FILE_MENTIONS` | F07 (its draft's R26) | it turns off what a submitted mention attaches |
| `autocomplete:accept`, `autocomplete:dismiss`, `autocomplete:next`, `autocomplete:previous`, `command:help`, `help:dismiss` | F02 | every keybinding action is F02's |
| `system/commands_changed` | F01 | F01 owns every message subtype |
| the in-app `/plugin` subcommand aliases (`new`, `i`, `remove`, `rm`, `autoremove`) | F10 | plugins and marketplaces |
| the aliases of bundled prompt commands (`checkup`, `routines`, `setup-cowork`, `ship`, `ship:steward`, and the ones passed through a variable such as that of `/loop` and `/code-review`) | the families of those commands | an alias goes with its bundled command |
| `/remote` (`/session`), `/rc` (`/remote-control`), `/tp` (`/teleport`), `/app` (`/desktop`), `/ios` and `/android` (`/mobile`), `/peers` (`/list-agents`) | stay F03 rows under R5, but their scope should follow their command's row in F12, F13 or F14 | if that family withdraws its command under D46 or the vendor-flag rule, the alias should be withdrawn with it; F03 did not trace the enabling conditions (`Wn()`, `zon()`, `Yl()` and the others) |
