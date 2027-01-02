# ryuzi-shell: how the shell draws and takes input, and where a plugin's tree could go

> Research note of 2027-01-01 for [the spec of mods](../spec.md), which answers the questions at its end.

Paths without a root are under `apps/cli/src/adapters/input/tui/`.

## Answer

- **State to cells is hand-written.** `Shell::run` (shell.rs:3158) → `read_effects` (2972) → `draw_with` (4222) → `frame_at` (3649) builds `view::Frame` of strings (view.rs:2334) → `Widget for &Frame` (view.rs:2451): `draw` (2622) writes rows with `set_stringn` and returns a `Role` per row, then `theme::paint` (theme.rs:1512) and `own_colours::paint` colour them → ratatui diffs (joined.rs:199).
- **There is no general layout.** No use of ratatui `Layout`, `Constraint`, `Block` or wrap widgets (searched `tui/`; crate at apps/cli/Cargo.toml:11, crossterm 0.29). Positions are arithmetic (`shown_draft`, `room`, `top_above`, view.rs:3675-3737); borders are drawn as characters (diff_panel/beside.rs:215-222); wrapping is `wrap::hard` (wrap.rs:53) and `view::Laid` (view/laid.rs:9-58). No rows/columns/flex/nesting. So a tree needs a new layout pass; its result can be rows plus style spans in the present buffer (a fact about the code, not a decision).
- **Three renderers** share the `Frame`: fullscreen (ratatui), classic (strings, `classic_frame` view.rs:4415), screen reader (flat lines) (shell.rs:261-268, 4267-4514).
- **Redraw is event-driven**, with no frame rate: one draw per loop pass, skipped while input is queued (shell.rs:3014) or when `Shown` is unchanged (shell.rs:300-340, 4259). Wake-ups come from the earliest of the deadlines (3051-3067): spinner 120 ms, poll 40 ms, blink 500 ms (conversation.rs:184-196). Threads wake it with `console.waker()` (terminal/reading.rs:335).
- **Keys** go through one table: `focused_contexts` (shell.rs:1085-1133) → `bind` (1141) → action or handler. Contexts `AbovePrompt*`, `Pane`, `PaneField` and their default keys already exist (keybindings.rs:39-43, 204-220), but only the diff column uses them (diff_panel/side.rs:474-480).
- **Clicks have no hit tree.** `Shell::mouse` (shell.rs:1484) asks each region in turn: diff column, panel option, draft cell, link, transcript `Target::{Result, Jump}` (result_clicks.rs:17).

## Details for the spec

Places (fullscreen):

| Place | Owner | Reference component it could serve |
|---|---|---|
| Header, notices | view.rs:3221 `above_with` | Welcome, InfoNotice |
| Transcript rows | view.rs:1014-1330 `Entry::laid_held`; call rows `call_rows` 3024 | UserMessage, AssistantMessage, ToolUse, ToolResult, ToolGroup |
| Spinner, tip | view.rs:2843-2850 | Spinner |
| Box above composer (`/diff`), list, notice | view.rs:2795-2896; `free_above` 3734 | nearest to AbovePrompt |
| Panels and dialogs, replacing the composer | `Frame.panel: Vec<String>`; conversation/panels.rs; view.rs:2651-2761 | AskUserQuestion, Ask |
| Composer, rules | view.rs:2763-2787 | Placeholder |
| Status line rows | status_line.rs:273; view.rs:2920 | StatusLine |
| Footer | view.rs:2897-2904 | PromptHint, SessionMode |
| Right column | diff_panel/side.rs, beside.rs; view.rs:2407-2410, 2593-2614 | Pane |

The component names are from `claude-code.d.ts` line 14700. No Ryuzi place was found for BesidePrompt (right of the prompt), Backdrop, Underlay, Placed or ContextMenu.

- **Side pane.** One exists, but it belongs to the diff: `Frame.side: usize` and `beside: Option<diff_panel::beside::Drawn>`. In the way: (a) typed to one content and one occupant; (b) width rule fixed: at least 110 columns, 45 %, at most 90, transcript keeps 70 (beside.rs:28-36, 204-213); (c) none in classic or screen reader, and hidden in the detailed transcript (side.rs:167-189); (d) focus, mouse, selection (`selection.beside`) and `pane:*` actions name the diff (side.rs:464-610).
- **Wrapped tool row.** Line wrapping of a long call already works (view.rs:3024). A mod *wrapping* a row (own tree around the built-in one) meets: a row is `Laid` strings with no container; colour is one `Role` per screen row, so two boxes side by side cannot have their own roles (theme.rs:1435); clicks and hover address a whole entry index; the layout cache is keyed on entries and `LayoutInputs` (view.rs:3160-3218), so plugin output must join the key; classic prints rows once into scrollback and cannot redraw them (shell.rs:4332-4336).
- **Styled regions.** Ready pieces: `(row, from, to, Style)` spans (`Frame.panel_styles`, `diff::Boxed.styles`), and a foreground-only ANSI path for status lines (status_line.rs:273-300).
- **Themes.** `Colours { palette, level, struck }` (theme.rs:108) with a fixed `Palette` struct (498), built-ins plus profile custom themes (theme/custom.rs). Lookup by token name exists (`Palette::token`), but reads the built-in preset only, not custom overrides. `theme.rs` reads the profile folder only; plugin themes are F10 R50.
- **Open F02 tickets nearby** (`docs/specs/2026-12-18-f02-terminal-interaction/tickets/`): 172 (diff sidebar keeps width and base, ready-for-agent; R74 partial), 176 (every tool's rows in verbose and wrapped views, ready-for-agent). 23, 117 and 48 are done.
- **ADRs.** No ADR found that chooses a rendering or layout design. 0030 records that fullscreen is the reference's default.

## Not found

- Nothing was run: redraw cost of a plugin tree and behaviour at resize are not tried.
- No `AbovePrompt` band, generic pane, plugin status or plugin theme code in `tui/`.
- Not every panel module or the reader renderer was read. Open fullscreen or theme tickets were not checked one by one beyond 172 and 176.

## Questions for the user

- Must mod drawing work in the classic and screen-reader renderers, or in fullscreen only as the reference's right-hand column does here? (Check the reference first.)
