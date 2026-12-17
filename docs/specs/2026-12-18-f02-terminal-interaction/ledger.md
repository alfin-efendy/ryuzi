# Ledger: F02 terminal interaction

Requirements: [spec.md](spec.md). Rules: product-parity R8 and R14.

The ticket cells stay `—` until ticket 26 of the docs-restructure-parity-audit plan cuts this family's tickets and names the work ticket of each open row.

| Requirement | State | Proof or gap | Ticket |
|---|---|---|---|
| R1 | measured | `fixtures/terminal/first-run-120x40.json; fixtures/terminal/first-run-80x24.json; fixtures/terminal/relaunch-trusted-workspace.json` gap: Ryuzi shows no first-run screens (`tests/terminal_shell.rs` pins a profile without onboarding as unsupported), and no test compares the relaunch | — |
| R2 | measured | `fixtures/terminal/theme-diff-preview-120x40.json; fixtures/terminal/first-run-120x40.json` gap: Ryuzi has no theme, lists `/theme` and does nothing on Enter, and does not read the `theme` setting | — |
| R3 | unmeasured | gap: nothing records custom themes, and Ryuzi has none | — |
| R4 | unmeasured | gap: nothing records the highlighting toggles; Ryuzi has no Ctrl+T in a theme picker and reads neither the setting nor the variable | — |
| R5 | unmeasured | gap: nothing records the colour variables, and Ryuzi reads none of them | — |
| R6 | partial | `src/adapters/output/settings.rs::only_default_chooses_the_classic_renderer; tests/terminal_exit.rs::exit_paths_under_cmd; tests/terminal_composer.rs::composer_editing_in_the_classic_renderer` gap: the renderer variables are not read, and the classic cases of `fixtures/terminal/console-mode-classic-80x24.json`, `fixtures/terminal/lone-esc-hold-classic-120x40.json` and `fixtures/terminal/esc-key-pairs-classic-120x40.json` are compared by no test | — |
| R7 | partial | `tests/terminal_default_renderer.rs::editor_name_paste_threshold_and_tui_noops; src/adapters/input/tui/terminal.rs::turn_keys_renderer_switch` gap: `fixtures/terminal/kept-classic-frame-after-tui.json` and `fixtures/terminal/first-key-mode-rewrite-120x40.json` are compared by no test | — |
| R8 | unmeasured | gap: nothing records the fullscreen offer, and Ryuzi has none | — |
| R9 | partial | `tests/terminal_exit.rs::forced_termination_strikes_and_fallback; tests/terminal_exit.rs::seeded_pending_entries_by_age_host_and_process; src/domain/renderer.rs::a_second_strike_turns_fullscreen_off` gap: `fixtures/terminal/forced-kill-mid-frame.json` and `fixtures/terminal/reused-pid-old-pending.json` are compared by no test | — |
| R10 | partial | `tests/terminal_default_renderer.rs::header_paths_are_cut_by_grapheme_and_cell; tests/terminal_default_renderer.rs::a_path_wider_than_the_screen_in_the_dialog_and_the_header; src/adapters/input/tui/view.rs::below_40_columns_the_header_wraps_its_text_beside_the_logo` gap: `fixtures/terminal/classic-header-path.json` is compared by no test, and the hide-path variable is not read | — |
| R11 | partial | `tests/terminal_default_renderer.rs::header_paths_are_cut_by_grapheme_and_cell` gap: `fixtures/terminal/header-combining-footer-row-120x40.json` is compared by no test, and the Windows Terminal measurement that decides ADR 0051 again is not taken | — |
| R12 | delivered | `tests/terminal_default_renderer.rs::the_header_and_frame_at_narrow_widths; src/adapters/input/tui/view.rs::a_frame_on_a_short_screen_leaves_out_its_footer_row; tests/terminal_default_renderer.rs::the_ctrl_c_hint_wraps_at_narrow_widths` | — |
| R13 | partial | `src/adapters/input/tui/view.rs::a_reply_is_drawn_as_the_comparator_draws_its_whitespace_and_markdown; src/adapters/input/tui/markdown.rs::markdown_is_drawn_without_its_markers; tests/terminal_default_renderer.rs::a_reply_breaks_a_long_word_from_the_row_it_follows` gap: `fixtures/terminal/reply-wrap-and-markdown-more-120x40.json` and `fixtures/terminal/reply-quote-depth-and-cells-120x40.json` are compared by no test, and `maxProseWidth` is not read | — |
| R14 | partial | `tests/terminal_default_renderer.rs::emoji_sequences_in_the_draft_transcript_and_header; src/adapters/input/tui/joined.rs::a_row_that_shows_or_showed_a_flag_is_written_whole_when_it_changes; src/adapters/input/tui/view.rs::notices_and_rules_are_measured_in_grapheme_cells` gap: `fixtures/terminal/editor-hint-graphemes-120x40.json` is compared by no test | — |
| R15 | partial | `src/adapters/input/tui/view.rs::a_long_result_wraps_five_cells_in_across_the_whole_width` gap: a Bash call row wider than the screen is clipped at the screen's edge where the reference wraps it (the old parity check of 2026-12-13) | — |
| R16 | unmeasured | gap: nothing records `verbose` or `viewMode` on the screen, and Ryuzi reads neither | — |
| R17 | partial | `src/adapters/input/tui/tests/panel.rs::ctrl_c_leaves_the_detailed_view_and_keeps_the_draft; src/adapters/input/tui/tests/panel.rs::ctrl_d_and_a_paste_leave_the_detailed_view_unchanged; fixtures/settings/settings-key-order-and-detailed-view-120x40.json` gap: Ctrl+E (show all) and the Transcript context's other keys are not built or measured | — |
| R18 | unmeasured | gap: nothing records `/focus`; Ryuzi lists it and does nothing on Enter | — |
| R19 | unmeasured | gap: nothing records `/brief` or Ctrl+Shift+B, and Ryuzi has neither | — |
| R20 | partial | `src/adapters/input/tui/terminal.rs::native_wheel_counts_notches_and_ignores_movement; src/adapters/input/tui/view.rs::a_transcript_taller_than_the_screen_scrolls_the_header_away; src/adapters/input/tui/view.rs::a_panel_leaves_the_top_row_blank_when_only_one_row_of_an_entry_fits` gap: row 0 above a permission prompt when a one-row entry's last row is the top row; `fixtures/terminal/scroll-hint-cells-120x40.json` and `fixtures/terminal/scroll-hint-cells-80x24.json` are compared by no test; the Scroll context's other keys and `autoScrollEnabled` are not built | — |
| R21 | unmeasured | gap: nothing records the wheel speed; Ryuzi lists `/scroll-speed` and does nothing on Enter | — |
| R22 | unmeasured | gap: nothing records mouse selection, and Ryuzi has none | — |
| R23 | unmeasured | gap: nothing records message timestamps, and Ryuzi has none | — |
| R24 | partial | `src/adapters/input/tui/tests.rs::the_spinner_plays_its_frames_forward_then_back; src/adapters/input/tui/tests.rs::the_spinner_shows_the_elapsed_seconds_after_16_seconds_without_reply_text` gap: `fixtures/terminal/turn-spinner-row-120x40.json` is compared by no test, and the spinner verbs and tips settings are not read | — |
| R25 | unmeasured | gap: nothing records reduced motion, and Ryuzi does not read `prefersReducedMotion` | — |
| R26 | partial | `src/adapters/input/tui/tests.rs::a_turn_of_a_minute_or_more_shows_minutes_and_rounded_seconds` gap: Ryuzi counts the time a permission prompt was open, where the reference leaves it out, and does not read `showTurnDuration` | — |
| R27 | unmeasured | gap: nothing records a configured status line, and Ryuzi runs none | — |
| R28 | unmeasured | gap: nothing records the setup that `/statusline` starts; Ryuzi lists it and does nothing on Enter | — |
| R29 | unmeasured | gap: nothing records `subagentStatusLine`, and Ryuzi has none | — |
| R30 | partial | `src/adapters/input/tui/tests/shortcuts.rs::measured_rows_at_all_three_sizes; src/adapters/input/tui/tests/shortcuts.rs::only_an_empty_draft_opens; fixtures/terminal/shortcuts-panel-120x40.json` gap: the footer badges, the Footer context's keys and the footer variables are not built | — |
| R31 | partial | `src/adapters/input/tui/composer.rs::color_argument_rows_narrow_to_the_typed_prefix; src/adapters/input/tui/tests/argument_rows.rs::esc_closes_a_narrowed_color_list_and_backspace_draws_the_whole_list` gap: Enter on `/color` sets no prompt bar colour | — |
| R32 | measured | `fixtures/terminal/title-model-120x40.json` gap: Ryuzi sets a fixed title and clears it at exit, with no topic title, no `/rename` title and no title variable, and no test compares the fixture | — |
| R33 | unmeasured | gap: nothing records the progress sequences, and Ryuzi writes none | — |
| R34 | unmeasured | gap: nothing records inline images, and Ryuzi draws none | — |
| R35 | unmeasured | gap: nothing records the notification channels, and Ryuzi sends no notification | — |
| R37 | unmeasured | gap: nothing records `companyAnnouncements`, and Ryuzi shows none | — |
| R38 | unmeasured | gap: nothing records the nudges, and Ryuzi shows none | — |
| R40 | unmeasured | gap: nothing records screen-reader output; Ryuzi shows `--ax-screen-reader` in help only | — |
| R41 | partial | `tests/terminal_composer.rs::composer_editing_in_the_fullscreen_renderer; tests/terminal_composer.rs::composer_editing_in_the_classic_renderer; tests/terminal_default_renderer.rs::queued_composer_keys` gap: `fixtures/terminal/composer-newlines-and-escape-120x40.json` and `fixtures/terminal/composer-keys-queued-classic-120x40.json` are compared by no test | — |
| R42 | partial | `tests/terminal_composer.rs::composer_pastes_up_to_800_characters_inline; tests/terminal_default_renderer.rs::a_second_paste_expands_the_last_placeholder; src/adapters/input/tui/keys.rs::a_bracketed_paste_is_one_input_across_reads` gap: `fixtures/terminal/paste-hint-clear-classic-120x40.json` is compared by no test | — |
| R43 | unmeasured | gap: nothing records image paste or the attachments row, and Ryuzi has neither | — |
| R44 | delivered | `src/adapters/input/tui/composer.rs::up_on_the_first_row_recalls_the_history_and_down_restores_the_draft; src/adapters/input/tui/composer.rs::the_history_skips_a_draft_equal_to_the_last_one_kept` | — |
| R45 | measured | `fixtures/terminal/composer-history-search-120x40.json` gap: Ryuzi has no history search | — |
| R46 | measured | `fixtures/terminal/composer-stash-replacement-120x40.json` gap: Ryuzi has no draft stash | — |
| R47 | measured | `fixtures/terminal/composer-undo-steps-120x40.json` gap: Ryuzi has no undo | — |
| R48 | partial | `src/adapters/input/tui/composer.rs::esc_twice_clears_the_draft_into_the_history` gap: Ctrl+L and Cmd+K are not built, and `fixtures/terminal/draft-escape-120x40.json` is compared by no test | — |
| R49 | partial | `tests/terminal_composer.rs::composer_ctrl_g_edits_the_draft; tests/terminal_default_renderer.rs::the_editor_name_from_the_ide_table; tests/terminal_default_renderer.rs::editor_names_are_trimmed_and_every_ide_key_is_named` gap: the editor hint for grapheme clusters in `VISUAL` (`fixtures/terminal/editor-hint-graphemes-120x40.json`) is compared by no test | — |
| R50 | unmeasured | gap: nothing records Vim mode, and Ryuzi has none | — |
| R51 | unmeasured | gap: nothing records `--prefill`, and Ryuzi does not fill the draft from it | — |
| R52 | unmeasured | gap: nothing records the emoji typeahead, and Ryuzi has none | — |
| R53 | unmeasured | gap: nothing records spell checking, and Ryuzi has none | — |
| R54 | unmeasured | gap: nothing records hidden characters, and Ryuzi does not show them | — |
| R55 | partial | `tests/terminal_waiting.rs::waiting_keys_s_send_now; src/adapters/input/tui/tests.rs::waiting_classic_shows_queue` gap: Ctrl+X Enter is not built, and `fixtures/terminal/queued-prompt-120x40.json` is compared by no test | — |
| R56 | partial | `tests/terminal_composer.rs::lone_esc_hold_and_meta_pairs; tests/terminal_default_renderer.rs::esc_pairs_and_the_keys_after_esc; tests/terminal_default_renderer.rs::more_keys_after_esc; src/adapters/input/tui/keys.rs::only_measured_keys_join_a_held_escape` gap: AltGr text and the kitty key encodings are not decoded as the reference decodes them | — |
| R57 | partial | `src/adapters/input/tui/tests/shortcuts.rs::measured_keys; src/adapters/input/tui/tests/shortcuts.rs::other_keys_keep_their_handlers_and_detailed_view_owns_its_keys` gap: Ryuzi parses a fixed set of keys with no action table, and most actions (among them Meta+P, Meta+T, Meta+O, Shift+Up and Shift+Down, Ctrl+T, Ctrl+X Ctrl+K and the Agents, Pane, Settings and Plugin contexts) have no key; `fixtures/terminal/composer-model-key-120x40.json` is compared by no test | — |
| R58 | measured | `fixtures/terminal/composer-tasks-key-and-keybindings-120x40.json` gap: Ryuzi reads no keybindings file and does nothing on `/keybindings` | — |
| R59 | partial | `tests/terminal_shell.rs::composer_opens_after_trust_and_ctrl_c_twice_exits_at_120x40; tests/terminal_default_renderer.rs::the_ctrl_c_hint_wraps_at_narrow_widths; tests/terminal_default_renderer.rs::esc_on_a_typed_draft_after_an_armed_exit` gap: `fixtures/terminal/ctrlc-window-120x40.json` and `fixtures/terminal/esc-window-ctrlc-classic-120x40.json` are compared by no test | — |
| R60 | delivered | `tests/terminal_exit.rs::exit_paths_under_cmd` | — |
| R61 | partial | `tests/terminal_exit.rs::console_modes_around_an_interactive_launch; tests/terminal_exit.rs::console_modes_after_ctrl_d_twice_and_a_forced_kill; tests/terminal_exit.rs::exit_paths_under_cmd` gap: `fixtures/terminal/boot-check-classic-settings.json` and `fixtures/terminal/forced-kill-mid-frame.json` are compared by no test | — |
| R62 | delivered | `tests/terminal_composer.rs::resize_with_a_draft_under_cmd; src/adapters/input/tui/tests/shortcuts.rs::resize_redraws_an_open_panel` | — |
| R63 | unmeasured | gap: nothing records `/terminal-setup`; Ryuzi lists it and does nothing on Enter | — |
| R64 | unmeasured | gap: nothing records how the terminal variables change the screen, and Ryuzi reads none of them | — |
| R65 | partial | `tests/terminal_questions.rs::question_three_questions; src/adapters/input/tui/question.rs::single_multi_select_shows_submit_tab_and_review; src/adapters/input/tui/question.rs::revisit_change_untoggle_and_review_cancel` gap: the preview-format variable is not read | — |
| R66 | unmeasured | gap: nothing records the screen diagnostics, and Ryuzi has none | — |
| R67 | measured | `fixtures/terminal/composer-shell-mode-120x40.json; fixtures/terminal/composer-shell-history-120x40.json; fixtures/terminal/composer-shell-escape-120x40.json; fixtures/terminal/composer-shell-completion-120x40.json; fixtures/terminal/composer-shell-background-120x40.json` gap: Ryuzi has no shell mode in the composer | — |
