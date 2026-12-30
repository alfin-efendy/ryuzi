# Verification: F02 terminal interaction

The second agent's check of the draft (R10 of the docs-restructure-parity-audit spec), on 2026-12-18. The agent started with a fresh context and read only this folder, the reference (the `modules/` folder of the reference build 2.1.337, searched, never run) and the code of the repository, before it read the first author's report. It applied the run's ownership rules for the family verifiers and the orchestrator's ruling for this ticket.

## Method

- Every reference evidence quote of `spec.md` and `research/surface.md` (379 quotes before the fixes, 388 after) was searched as fixed text in the chunk it names. All were found.
- Every proof of `ledger.md` (101) was looked up: each `<file>.rs::<function>` as a `fn` in that file, and each fixture path as a file of `tests/fixtures/`. All exist. The three fixtures of the acceptance examples exist.
- The keybinding-action, slash-command, option, env-var and setting-key searches of the root spec were run again. The counts equal the root spec's (178, 101, 124, 1427 and 390, 237). The 178 action strings equal the 178 keybinding rows of the surface list, one for one.
- Every env-var name that the filter of spec D9 matches and the surface list did not hold was read at its call site, and the top-level setting keys were read for any whose effect is the screen.
- The rows below were then read one by one against the reference and the code.

## Rows checked

26 requirement rows, and the option, keybinding-action and env-var parts of the surface list.

| Row | Checked against | Result |
|---|---|---|
| R2 | `chunk-apeq4vjx.js`: the `theme` descriptor; `crates/ryuzi-engine/src/domain/command.rs`: `theme` listed, `Composer::run` returns `None` for it | matches |
| R3 | `chunk-z0vtgbmd.js`: the ThemePicker context binds `ctrl+e` to `theme:editCustom` | matches |
| R4 | `chunk-z0vtgbmd.js`: the ThemePicker context binds `ctrl+t` to `theme:toggleSyntaxHighlighting` | matches |
| R7 | `apps/cli/src/adapters/input/tui/composer/enter_run_menu.rs`: `("tui", "classic")` and `("tui", "fullscreen")` switch the renderer | matches |
| R17 | `chunk-z0vtgbmd.js`: the Transcript context binds `ctrl+e`, `ctrl+c`, `escape` and `q` | matches |
| R19 | `chunk-q16xncwp.js`, `chunk-7efwbsvy.js`, `chunk-dtmdgz2w.js` | mismatch 1 |
| R20 | `chunk-z0vtgbmd.js`: the Transcript and Scroll contexts bind the line, half-page, page and end keys and the wheel | matches |
| R21 | `chunk-apeq4vjx.js`: `scroll-speed` is enabled in the fullscreen renderer outside the listed terminals | matches |
| R22 | `chunk-z0vtgbmd.js`: the Scroll context binds the copy and the eight extend keys | matches |
| R28 | `crates/ryuzi-engine/src/domain/command.rs`: `statusline` is a prompt command that `Composer::run` does not run | matches |
| R30 | `chunk-z0vtgbmd.js`: the Footer context binds its eight actions | matches |
| R35 | `chunk-gw03y702.js`, the notification sender that reads the presence check | mismatch 2 |
| R38 | `chunk-80qeha5t.js`, `chunk-whmb4qsf.js`: `breakReminder` and `quietHours` are read from the settings with `/wellbeing` disabled | matches |
| R40 | `chunk-gw03y702.js`; the run's rule on root options | mismatch 3 |
| R43 | `chunk-z0vtgbmd.js`: the Attachments context binds right, left, Backspace, Delete, down and Esc | matches |
| R45 | `chunk-z0vtgbmd.js`: the HistorySearch context binds its five actions | matches |
| R51 | the run's rule on root options | mismatch 3 |
| R56 | `chunk-ajg1nr7c.js`: `CLAUDE_CODE_ALTGR_AS_TEXT` is read there and returned by neither env-var search | matches |
| R57 | `chunk-z0vtgbmd.js`: the action list | mismatch 4 |
| R58 | `chunk-apeq4vjx.js`: `/keybindings` is enabled by a vendor flag that defaults on (`tengu_keybinding_customization_release`, `!0`) | matches |
| R60 | `chunk-apeq4vjx.js`: `exit` with the alias `quit`; `crates/ryuzi-engine/src/domain/command.rs` and `apps/cli/src/adapters/input/tui/composer/enter_run_menu.rs`: `exit` with the alias `quit` runs `Effect::Exit` | matches |
| R64 | `chunk-gw03y702.js`, `chunk-1amd2jfc.js` | mismatch 5 |
| R65 | `chunk-7efwbsvy.js`: "Review your answers" | matches |
| R67 | `chunk-7efwbsvy.js`: `!` at the start of the draft sets the `bash` mode | matches |
| R70 | `chunk-apeq4vjx.js`: `/wellbeing` with `isEnabled:()=>!1` | matches |
| R71 | `chunk-w5hzhzjk.js`: `keybindingFlavor` "Deprecated: no longer has any effect." | matches |
| D3 | `chunk-z0vtgbmd.js`: the binding blocks write the context capitalized (`context:"Chat"`), the actions lowercase (`chat:submit`) | matches; see Findings |

## Mismatches and fixes

1. **R19 and `--brief`.** The draft gave `--brief` and its variable to F08. By the orchestrator's ruling `--brief` is a root option and F01's, and `/brief` stays F02's. The reference also enables both `/brief` and Ctrl+Shift+B only while brief mode is on (`cns()`: `CLAUDE_CODE_BRIEF` or the vendor flag; the key checks `isBriefEnabled()`). Fixed: R19 reads "When brief mode is on (F01's `--brief` root option or its variable), `/brief` and Ctrl+Shift+B toggle the brief-only view", and "Ownership in this family" and D11 name `--brief` as F01's.
2. **`CLAUDE_CODE_DISABLE_NOTIFICATION_PRESENCE_CHECK` under R36.** The presence check stops the local notification as well as the mobile push (`localSent:!1,disabledReason:"user_present"`). Fixed: the row points to R35, which is `in`.
3. **Root options in the surface list.** `--ax-screen-reader`, `--prefill` and `--prefill-b64` were F02 items (D11). The run's rules give every root option to F01. Fixed: the three option rows are removed, R40 and R51 name the options as F01's and keep the screen and draft behaviour, and D11, "Ownership in this family" and the completeness statement say so.
4. **`strip:jump1` to `strip:jump9` missing.** The action list in `chunk-z0vtgbmd.js` holds nine actions with a digit, which the search pattern `[a-zA-Z]+:[a-zA-Z]+` misses. Fixed: nine keybinding rows under R57; the completeness statement gives the wider pattern and its count (187); the spec's counts of actions go from 178 to 187.
5. **Env-var names of the filter missed.** `CLAUDE_AX_PREPARK_MS` times the screen-reader announcements (`Math.min(r.CLAUDE_AX_PREPARK_MS??k,H)` beside `CLAUDE_AX_STARTUP_QUIET_MS`), and `INTELLIJ_TERMINAL_COMMAND_BLOCKS` and `INTELLIJ_TERMINAL_COMMAND_BLOCKS_REWORKED` identify a JetBrains terminal for the scroll workaround. Fixed: rows under R40 and R64 (68 names of D9, 69 env-var rows with `CLAUDE_CODE_ALTGR_AS_TEXT`), and "Not reached" names the other names read and left.

No row changed its scope. The surface list now holds 0 option rows, 187 keybinding-action rows and 69 env-var rows.

## Boundary items

Items this family leaves to another family, with the family that should own them:

| Item | Kind | Family | Why |
|---|---|---|---|
| `--ax-screen-reader` | option | F01 | root option; R40 owns the screen-reader output it starts. F01's approved surface list does not hold it |
| `--prefill`, `--prefill-b64` | option | F01 | root options; R51 owns the draft they fill. F01's approved surface list does not hold them |
| `--brief` | option | F01 | root option (the orchestrator's ruling); R19 owns the view. F01's approved surface list does not hold it |
| `CLAUDE_CODE_BRIEF` | env-var | F01 or F08 | turns on brief mode with `--brief`; it should sit with the row that owns `--brief`, or with F08 if brief mode's tool is F08's |
| `showThinkingSummaries` | setting-key | F05 | thinking display |
| `todoFeatureEnabled` | setting-key | F12 | the task list |
| `themes` | setting-key | F10 | a member of the plugin manifest schema |
| `clawdFileProgressEnabled` | setting-key | F14 | the progress line of a connector file transfer |
| `/copy` | slash-command | F13 | local clipboard integration |
| `/btw` | slash-command | F05 | a side question during a Turn |
| `AskUserQuestion`, `Bash` | tool | F08 | the tools behind R65's dialog and R67's shell mode |
| `FORCE_CODE_TERMINAL`, `CLAUDE_CODE_NOTIFICATIONS_HOST`, `TERMINAL` | env-var | F13 | hosts and terminal programs |
| `CLAUDE_CODE_TMUX_SESSION`, `CLAUDE_CODE_TMUX_PREFIX`, `CLAUDE_CODE_TMUX_PREFIX_CONFLICTS`, `TMUX_PANE` | env-var | F12 | background Sessions and teammates in tmux |
| `CLAUDE_CODE_RESUME_HINT_COMMAND` | env-var | F06 | the resume hint at exit |

## Findings for the orchestrator

- **Root spec example cell.** The item form table of product-parity writes the keybinding-action example as `Chat:submit`. The reference's action list writes `chat:submit`; `Chat` is the context name of the binding blocks. This family uses the reference's form (D42, D3). The root spec is not changed here.
- **`/brief` and a vendor flag.** `/brief` is enabled only by `tengu_kairos_brief_config.enable_slash_command`, which defaults to false; locally only the internal override variable `CLAUDE_INTERNAL_FC_OVERRIDES` can turn it on. The row stays `in` with the key; whether that variable counts as "a user or script can turn it on locally" is the orchestrator's to settle with the other families.
- **F01 and the four root options.** F01's approved surface list takes 14 root options and does not list `--ax-screen-reader`, `--prefill`, `--prefill-b64` or `--brief`. Under the run's rule they are F01's; until F01 lists them they sit in no surface list.
