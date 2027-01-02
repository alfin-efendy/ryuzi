---
title: "F02 terminal interaction: the interactive screen, the composer, keybindings, themes, status and notifications, accessibility and terminal restoration"
spec_id: f02-terminal-interaction
status: approved
size: standard
created: 2026-12-18
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:2ecf09b3676a5605a59656be5012ce88c5b6be1357f6e80a962a4858251191d9"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F02 terminal interaction: the interactive screen, the composer, keybindings, themes, status and notifications, accessibility and terminal restoration

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F02: the interactive screen and its two renderers, the composer and its draft, the keybinding actions and the keybindings file, themes, the status line, the spinner and notifications, accessibility, and leaving the terminal usable at exit. Each capability is one requirement row with its reference evidence and its scope. The state of each row and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As a terminal user, I can edit multiline input, see partial replies and leave the terminal usable." Its distinguishing observation: "At fixed sizes, inspect draft, focus, cursor, scrollback and shell state across paste, resize, cancel and exit in each advertised view. Check accessible output separately."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic".

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids and paths of the verbatim register and contract parts.

## Goals, non-goals, anti-goals

- Goal: every F02 item the extraction method of the root spec returns is owned by one row here.
- Goal: a terminal user can tell from the ledger which screen, composer, key and exit behaviours Ryuzi matches today.
- Non-goal: closing a gap or measuring the reference again. Rows without a measurement stay `unmeasured`.
- Non-goal: the effect of a keybinding action whose subject is another family's. F02 owns the key and the context it is bound in; the family of the action's subject owns what the action does.
- Anti-goal: a key, a theme colour or a screen row Ryuzi invents. A row Ryuzi draws has the reference's cells, or it is not drawn.

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | A first launch shows the theme picker first, then the other first-run screens; a relaunch in an accepted workspace opens on the composer frame with no first-run screen. | chunk-k4y2synw.js: "Choose the text style that looks best with your terminal"; research/register.md, the first run and relaunch rows | in; Deviates: ADR 0021 |
| **R2** | `/theme` and the `theme` setting choose one of the built-in themes (auto, dark, light, their colorblind-friendly and ANSI forms) in a picker that previews the choice, saves it on Enter and restores the prior theme on Esc. | chunk-d1n3ca8w.js: ""dark-daltonized":"Dark mode (colorblind-friendly)""; chunk-apeq4vjx.js: "type:"local-jsx",name:"theme",description:"Change the theme""; research/register.md, the theme picker row | in |
| **R3** | A custom theme, `custom:<slug>`, is created and edited from the theme picker (Ctrl+E) and saved in the profile's themes folder. | chunk-w5hzhzjk.js: "n().startsWith("custom:")"; chunk-z0vtgbmd.js: ""ctrl+t":"theme:toggleSyntaxHighlighting","ctrl+e":"theme:editCustom"" | in |
| **R4** | Code blocks and diffs are syntax highlighted, and highlighting is turned off by Ctrl+T in the theme picker, the `syntaxHighlightingDisabled` setting or the syntax-highlight environment variable. | chunk-w5hzhzjk.js: "describe("Whether to disable syntax highlighting in diffs" | in |
| **R5** | The colours drawn follow the terminal's colour support and the colour variables (`NO_COLOR`, `FORCE_COLOR`, `COLORTERM`, `COLORFGBG`, the tmux true-colour and strikethrough overrides). | chunk-3h0y5qf6.js: "if(l.COLORTERM==="truecolor")return 3" | in |
| **R6** | The interactive screen has two renderers: fullscreen (the alternate screen with virtual scrollback, the default) and classic (the main screen), chosen by the `tui` setting and the renderer environment variables. | chunk-w5hzhzjk.js: "Terminal UI renderer. "fullscreen" uses the flicker-free alt-screen renderer with virtualized scrollback"; research/register.md, the exit paths and `/tui` row | in |
| **R7** | `/tui` names the running renderer; `/tui classic` or `/tui fullscreen` does nothing when that renderer runs, and otherwise saves the choice and relaunches the Session in it at the same terminal size. | chunk-apeq4vjx.js: "type:"local-jsx",name:"tui",description:"Set the terminal UI renderer"; research/register.md, the `/tui` no-ops row | in |
| **R8** | The classic renderer offers a trial of the fullscreen renderer, and remembers the answer across the relaunch it starts. | chunk-7efwbsvy.js: "if(r.CLAUDE_CODE_FORCE_FULLSCREEN_UPSELL)return!0" | in |
| **R9** | A fullscreen start that dies before it is healthy is recorded, and a second such start turns the fullscreen renderer off for that version, so later launches draw in the classic renderer. | chunk-2h7h8xbz.js: "if(e.crashAutoOff)return!1"; research/register.md, the forced kill and pending-entry rows | in |
| **R10** | The header draws the mark, the product and version, the Model and the workspace path, cuts the path by grapheme and cell, wraps beside the mark below 40 columns, and hides the path when asked. | chunk-6qgx1e3y.js: "s=r.CLAUDE_CODE_HIDE_CWD?"":o"; research/register.md, the header path rows | in |
| **R11** | The rows below a header path of combining marks keep the reference's placement. | chunk-6qgx1e3y.js: "s=r.CLAUDE_CODE_HIDE_CWD?"":o"; research/register.md, the mode footer below a header path of combining sequences row | in; Deviates: ADR 0051 |
| **R12** | The frame keeps its layout at narrow widths (below 80 and below 40 columns) and on short screens, where it leaves out its footer row and lowers the paste threshold. | chunk-0rpa05hx.js: "conversationColumns??(process.stdout.columns"; research/register.md, the composer below 80 columns and widths below 40 rows | in |
| **R13** | Replies are drawn as rendered Markdown (headings, lists, quotes, tables, code) with the reference's wrapping by cells, and their prose wraps at `maxProseWidth`. A table inside a list is drawn as a table, and a link ends where wide text follows it. | chunk-w5hzhzjk.js: "Maximum width, in terminal columns, of the prose in"; changelog 2.1.341: "tables inside lists showing as plain text"; changelog 2.1.353: "breaking when Chinese, Japanese or Korean text follows the port" | in |
| **R14** | Wide characters, emoji sequences and combining marks take the reference's cells in the draft, the transcript and the header. | chunk-598skg2w.js: "new Intl.Segmenter(void 0,{granularity:"grapheme""; research/register.md, the emoji and wide-character rows | in |
| **R15** | A tool call is drawn as its call row and an indented result row, and a call row wider than the screen wraps as the reference wraps it. | chunk-d6s07s7y.js: "children:"  \u23BF  "" | in |
| **R16** | The `verbose` setting shows full tool output instead of truncated summaries, and `viewMode` chooses the transcript view a Session starts in. | chunk-w5hzhzjk.js: "describe("Show full tool output instead of truncated summaries")"; chunk-w5hzhzjk.js: "describe("Default transcript view mode on startup")" | in |
| **R17** | Ctrl+O opens the detailed transcript, which shows everything (Ctrl+E) and closes on Esc, q or Ctrl+C while keeping the draft. | chunk-7efwbsvy.js: "Showing detailed transcript" | in |
| **R18** | `/focus` toggles the focus view, which shows only the prompt, a summary and the reply. | chunk-apeq4vjx.js: "name:"focus",description:"Toggle focus view: just your prompt, summary, and response"" | in |
| **R19** | F02 parses `--brief` and `RYUZI_BRIEF`. In brief mode Ctrl+Shift+B toggles the view of SendUserMessage deliveries. Ryuzi does not offer `/brief` because it requires a hosted flag. | chunk-q16xncwp.js: "isEnabled:()=>i().enable_slash_command"; chunk-8wnzpmd9.js: "let e=o.brief,g=r.CLAUDE_CODE_BRIEF"; chunk-z0vtgbmd.js: ""ctrl+shift+b":"app:toggleBrief"" | in |
| **R20** | The fullscreen transcript scrolls by line, half page, page and to either end with the scroll keys and the mouse wheel, follows new output when `autoScrollEnabled` is on, and draws its top row as the reference does when an entry is cut there. | chunk-w5hzhzjk.js: "describe("Auto-scroll the conversation view to bottom (fullscreen mode only)" | in |
| **R21** | The mouse wheel's speed is set by `/scroll-speed` and the scroll-speed variable, and ramps during fast scrolls when `wheelScrollAccelerationEnabled` is on, which Terminal.app, Ghostty and Rex turn off by default. | chunk-apeq4vjx.js: "name:"scroll-speed",description:"Adjust mouse wheel scroll speed""; changelog 2.1.352: "scroll acceleration to be off by default in Terminal.app, Ghostty and Rex" | in |
| **R22** | In fullscreen the mouse selects text and Shift extends it. A click and then a Shift-click select what lies between, and Shift+Left at an empty draft shows a cursor that selects, with Ctrl+] to open the link under it. A click chooses a row of a list, and the wheel scrolls what the pointer is over. `copyOnSelect` defaults to true and copies on release. Explicit copy also works. Mouse variables disable reporting or clicks. | chunk-7efwbsvy.js: "function Kyt(){return _e().copyOnSelect??!0}"; chunk-z0vtgbmd.js: ""ctrl+shift+c":"selection:copy""; changelog 2.1.345: "Added Shift-click to select text in fullscreen mode without dragging"; changelog 2.1.348: "`Shift+Left` at an empty prompt shows a cursor to select from"; changelog 2.1.339: "scrolling lists and panels that the pointer isn't over" | in |
| **R23** | The detailed transcript stamps each text reply above its body with the time and Model. `timeFormat` and `timeZone` format the stamp. Without the hosted flag, `showMessageTimestamps` changes no rows and has no `/config` toggle. | chunk-95501bc6.js: "It=Q(zj),Ft=fg(Kj),to=It&&Ft"; chunk-ysk8xgv5.js: "Show message timestamps"; `tests/fixtures/terminal/message-timestamps-120x40.json` | in |
| **R24** | The spinner row shows a verb, its frames, the elapsed time and tips, with the verbs and tips that `spinnerVerbs`, `spinnerTipsEnabled` and `spinnerTipsOverride` set. While the Model thinks it says so, with the effort. | chunk-w5hzhzjk.js: "describe('Customize spinner verbs."; chunk-7n4mfxe1.js: "return` with ${vge(kU(d))} effort`"; research/register.md, the spinner rows | in |
| **R25** | `prefersReducedMotion` reduces or turns off the animations (the spinner shimmer and flashes). | chunk-w5hzhzjk.js: "describe("Reduce or disable animations for accessibility" | in |
| **R26** | After a Turn a completion row names the time it worked, leaving out time spent at a permission prompt, as `showTurnDuration` allows. | chunk-w5hzhzjk.js: "describe('Show "Cooked for Nm Ns" after each assistant turn" | Withdrawn (2026-12-18: listed once, under f05/R2, by product-parity R6) |
| **R27** | The `statusLine` command runs with the Session's JSON on stdin and its output is drawn below the composer, with its padding, its refresh interval and the option to hide the Vim mode indicator. | chunk-w5hzhzjk.js: "describe("Custom status line display configuration")" | in |
| **R28** | `/statusline` sets up the status line from the user's shell prompt through a delegated setup that edits the user settings. | chunk-apeq4vjx.js: "name:"statusline"" | in |
| **R29** | `subagentStatusLine` draws a custom status line for each sub-agent row of the agent panel. | chunk-w5hzhzjk.js: "Custom per-subagent status line shown in the agent panel" | in |
| **R30** | The footer shows the mode row and `? for shortcuts`, opens the shortcuts panel on `?` in an empty draft, shows the pull request of the branch and then the badges that `footerLinksRegexes` match, and lets the user move to and open its items. | chunk-7efwbsvy.js: "? for shortcuts"; chunk-7efwbsvy.js: "return _e().prStatusFooterEnabled??!0"; research/register.md, the footer rows | in |
| **R31** | `/color` sets the prompt bar colour for the Session. | chunk-apeq4vjx.js: "name:"color",description:"Set the prompt bar color for this session"" | in |
| **R32** | The terminal title shows the product and the Session's topic, follows `/rename` when `terminalTitleFromRename` allows, is cleared at exit and is left alone when the title variable turns it off. | chunk-w5hzhzjk.js: "describe("Whether /rename updates the terminal tab title" | in; Deviates: ADR 0082 |
| **R33** | `terminalProgressBarEnabled` writes OSC 9;4 progress sequences during long operations. | chunk-w5hzhzjk.js: "describe("Emit OSC 9;4 progress sequences during long operations" | in |
| **R34** | Pasted and sent images appear as text in the composer and transcript even when the reference image variable is set. Neither writes graphics sequences outside the terminals of R92. | `tests/fixtures/terminal/image-paste-120x40.json` (`coverage`), chunk-cj49k6cx.js: "forced:r.CLAUDE_CODE_FORCE_TERMINAL_IMAGES" | in |
| **R35** | A desktop notification or a bell is sent through the channel `preferredNotifChannel` names (iTerm2, iTerm2 with bell, kitty, ghostty, the terminal bell or none). It names the Session and the start of the reply, unless `showNotificationPreviews` is false. | chunk-apeq4vjx.js: "case"iterm2_with_bell":case"kitty":case"ghostty":case"terminal_bell""; changelog 2.1.353: "to show the session's name and the start of Claude's reply" | in; Deviates: ADR 0106 |
| **R36** | Push notifications to the mobile app when input is needed or when the agent asks to, which wait for Ryuzi's own mobile host (product-parity/D19, ADR 0076). | chunk-w5hzhzjk.js: "describe("Push to mobile when a permission prompt or question is waiting" | deferred: server and web-app phase |
| **R37** | `companyAnnouncements` shows one of its announcements at startup. | chunk-w5hzhzjk.js: "describe("Company announcements to display at startup" | in |
| **R38** | In build 2.1.337, `breakReminder` and `quietHours` draw no nudge during sustained use, inside a quiet-hours window or when the window opens. | `tests/fixtures/terminal/break-nudges-120x40.json` (`summary` and `cases`) | in |
| **R39** | The session quality survey and its rating keys, whose answers go to the vendor's feedback service (product-parity/D5, ADR 0076). | chunk-w5hzhzjk.js: "that the session quality survey appears when eligible" | deferred: server and web-app phase |
| **R40** | The screen-reader mode (the `--ax-screen-reader` root option) and the accessibility variables draw screen-reader output (flat text, no decorative borders or animations, the native cursor) and time its announcements. Headings, quotes, link addresses, selections and the number of suggestions are said, lists are answered by number, questions of two answers by `y` or `n`, and a permission prompt takes a note. | chunk-ht86dyvc.js: "Render screen-reader friendly output (flat text, no decorative borders or animations"; changelog 2.1.347: "headings and quotes say what they are, `/` and `@` say how many suggestions"; changelog 2.1.348: "Added a note field to permission prompts in screen reader mode" | in |
| **R41** | The composer edits a multiline draft: Enter submits, Ctrl+J, backslash and Enter, and Alt+Enter insert a newline, and the readline keys move and delete by character, word and line. Ctrl+Y pastes back text deleted by Ctrl+K, Ctrl+W or Ctrl+U, and Alt+Y right after it puts the text that was deleted before in its place. | chunk-vd2jpngb.js: "kill-paste-hint", chunk-z0vtgbmd.js: ""ctrl+j":"chat:newline""; chunk-vd2jpngb.js: "ue.dispatch({type:"yankPop"})"; research/register.md, the composer editing rows | in |
| **R42** | A long paste becomes a numbered `[Pasted text #N +M lines]` placeholder past the threshold, with its hint, its expansion on a second paste and its edges, and a shorter paste is inserted whole. | chunk-19h2agpx.js: "D.match.startsWith("[Pasted text #")"; research/register.md, the paste rows | in |
| **R43** | On Windows Alt+V inserts an `[Image #N]` chip at the draft cursor. Left and Right cross it whole. Backspace at its end or Delete at its start removes it. The main composer has no attachments row. A question’s select option with text input uses the Attachments keys to browse and remove images. | `tests/fixtures/terminal/image-paste-120x40.json` (`expected.rule`), chunk-mj5w9p1s.js: "function svt", chunk-z0vtgbmd.js: "h=m?"alt+v":"ctrl+v"", "[h]:"chat:imagePaste"", "attachments:remove" | in; Deviates: ADR 0095 |
| **R44** | Up on the first row and Down on the last row walk the prompt history, and the draft comes back after the newest entry. | chunk-z0vtgbmd.js: "up:"history:previous",down:"history:next"" | in |
| **R45** | Ctrl+R opens a search over the prompt history that filters as the user types, cycles matches and scope, and accepts, runs or cancels the match. | chunk-z0vtgbmd.js: ""ctrl+r":"history:search""; research/register.md, the Ctrl+R history search row | in |
| **R46** | Ctrl+S stashes the draft and brings it back after the next submit, except a stashed `!` or `/` command, which waits for Ctrl+S. | chunk-z0vtgbmd.js: ""ctrl+s":"chat:stash""; research/register.md, the draft stash rows; changelog 2.1.348: "Fixed a stashed `!` or `/` command returning to the prompt by itself" | in |
| **R47** | Ctrl+_ undoes the draft's edits one step at a time. A paste, a completion and a history pick are steps of their own, and a draft that a sent recalled prompt replaced comes back. | chunk-z0vtgbmd.js: ""ctrl+_":"chat:undo""; research/register.md, the undo row; changelog 2.1.348: "Fixed undo (`Ctrl+_`) removing typed text along with a paste" | in |
| **R48** | Ctrl+L and Cmd+K draw the whole screen again and keep the draft, and Esc twice clears the draft into the history. | chunk-z0vtgbmd.js: ""ctrl+l":"chat:clearInput","cmd+k":"chat:clearScreen"" | in |
| **R49** | Ctrl+G edits the draft in the external editor that `VISUAL` or `EDITOR` names, and the newline hint names that editor as the reference names it. | chunk-z0vtgbmd.js: ""ctrl+g":"chat:externalEditor""; research/register.md, the editor name rows | in |
| **R50** | With `editorMode` set to `vim`, the draft supports INSERT, NORMAL, VISUAL and VISUAL LINE, their indicator, `vimInsertModeRemaps`, motions, operators, text objects, registers, repeat and undo. | chunk-d3cxpte3.js: "onDotRepeat"; chunk-w5hzhzjk.js: "Vim INSERT-mode key-sequence remaps" | in |
| **R51** | The text of the `--prefill` and `--prefill-b64` root options is put in the draft at launch without being submitted. | chunk-ht86dyvc.js: "new wi("--prefill <text>","Pre-fill the prompt input with text without submitting it"" | in |
| **R52** | Typing `:name` offers emoji shortcodes and replaces a complete `:name:`, unless `emojiCompletionEnabled` is false. | chunk-w5hzhzjk.js: "describe("When false, the :emoji: shortcode typeahead" | in |
| **R53** | `spellcheck` turns on spell checking of the draft. | chunk-w5hzhzjk.js: "describe("Turn on spell checking of the prompt input" | in |
| **R54** | Invisible characters show as `U+` codes on the recorded spans, and a copy holds the codes, unless the hidden-characters variable is 0. The draft stays unmarked, and no prompt text changes. | chunk-wt4btwz5.js: "r.CLAUDE_CODE_SHOW_HIDDEN_CHARACTERS", `hidden-characters-120x40.json` (unset, 1 and 0 in ticket 43); changelog 2.1.353: "Changed invisible characters to show as `U+` codes, which copied text includes" | in; Deviates: ADR 0106 |
| **R55** | While a Turn runs, Enter queues the draft, Up edits the queued messages, and Ctrl+X Enter and Ctrl+X Ctrl+S queue or send at once. A call that runs when a prompt is sent at once goes on in the background. | chunk-7efwbsvy.js: "Press up to edit queued messages, Enter to send them now"; chunk-z0vtgbmd.js: ""ctrl+x enter":"chat:queueSubmit","ctrl+x ctrl+s":"chat:sendNow""; chunk-7efwbsvy.js: "deliverWithoutCancel())return c("input_send_now_key")"; changelog 2.1.347: "sometimes stopping a subagent instead of moving it to the background" | in |
| **R56** | Keys are read as the reference reads them: a lone Esc waits for a following key, Esc and a key within the wait are Alt and that key, and AltGr text and the terminals' key encodings are decoded. | chunk-ajg1nr7c.js: "let t=e.CLAUDE_CODE_ALTGR_AS_TEXT;if(Ie(t))return"force""; research/register.md, the lone Esc and Esc pair rows | in |
| **R57** | Each keybinding action has its default keys. A press runs at most one action, trying the focused context first. With a background agent running, `chat:killAgents` asks for confirmation and a second chord within the window stops the agents; with a background shell alone it says that no background agents run. Shift+Up and Shift+Down raise and lower the effort of the Session. | chunk-z0vtgbmd.js: "context:"Global",bindings:{"ctrl+c":"app:interrupt""; chunk-7efwbsvy.js: "again to stop background agents"; changelog 2.1.354: "Added Shift+Up/Down (Apple Terminal: Ctrl+X then = or -) to set effort" | in; Deviates: ADR 0106 |
| **R58** | `/keybindings` creates and opens the user's keybindings file. Its blocks rebind, unbind (`null`) and chord actions per context with a 3-second chord timeout. Invalid entries produce diagnostics. A binding for Ctrl+C or Ctrl+D produces a diagnostic but takes effect. Pressing the rebound key twice runs the binding without exiting. | chunk-apeq4vjx.js: "Open your keyboard shortcuts file", chunk-b91r404j.js: "[keybindings] Chord timeout - cancelling", research/register.md, the Ctrl+T and `/keybindings` row, ticket 05’s `keybindings-file-120x40.json` (`expected.ctrlC`, `ctrlD`, `ctrlCPair` and `ctrlDPair`) | in |
| **R59** | Ctrl+C or Ctrl+D pressed twice within the window exits, or asks first where background work still runs (f12/R31) or the Session has a worktree to keep or remove (f12/R58). The first press shows `Press Ctrl-C again to exit` until it expires, and Esc after an armed exit acts on the draft. At a prompt or a form, twice within the window cancels it. | chunk-95xxf733.js: "Press ${u} again to exit"; research/register.md, the Ctrl+C rows; changelog 2.1.339: "doing nothing at permission prompts, in MCP server forms" | in |
| **R60** | `/exit` and `/quit` end the Session and exit, after the same questions as Ctrl+C pressed twice (R59). | chunk-apeq4vjx.js: "name:"exit",aliases:["quit"]"; research/register.md, the exit paths row | in |
| **R61** | Exit, an error and a forced kill leave the terminal usable: the console modes and the cursor are restored, the title is cleared, the alternate screen is left and the shell's scrollback is kept. | chunk-jejvrp4j.js: "this.restoreConsole="; research/register.md, the console mode and forced kill rows | in |
| **R62** | A resize rewraps the draft and the transcript, keeps the cursor at its place and redraws an open panel. | chunk-d49htyb6.js: "process.stdout.on("resize",k)"; research/register.md, the resize with a draft row | in |
| **R63** | `/terminal-setup` installs the terminal's newline key binding and the related terminal settings, with the terminal's own wording. | chunk-apeq4vjx.js: "type:"local-jsx",name:"terminal-setup"" | in |
| **R64** | The terminal is identified from its environment variables, which choose its key encodings, colours, images and notification channel. | chunk-c67krfr1.js: "hasVteVersion:a(await o.env.get("VTE_VERSION"))" | in |
| **R65** | The AskUserQuestion dialog pages through single choices, multiple choices and free text, then reviews answers. It shows no option previews: a question that carries one is refused, whatever `RYUZI_QUESTION_PREVIEW_FORMAT` says (f08/R20). | chunk-7efwbsvy.js: "Review your answers"; `tests/fixtures/authorization/ask-user-question-typed-answer-120x40.json`; changelog 2.1.339: "Removed option previews" | in |
| **R66** | The screen diagnostic variables log frame timing, flash repaints, record the terminal and exit after the first frame. | chunk-gw03y702.js: "CLAUDE_CODE_FRAME_TIMING_LOG:()=>" | in |
| **R67** | In the composer, `!` at the start of the draft enters shell mode, with its own history and Tab completion, Esc restoring a running command as a draft, and Ctrl+B sending it to the background. | chunk-7efwbsvy.js: "Tt.startsWith("!"))z.setMode("bash")"; research/register.md, the shell mode rows | in |
| **R68** | The push-to-talk key of voice input, which waits for Ryuzi's own hosts (product-parity/D19, ADR 0076). | chunk-7efwbsvy.js: "Br=If("voice:pushToTalk"" | deferred: server and web-app phase |
| **R69** | Ctrl+] opens a cloud artifact when no selection cursor stands on a link (R22), which waits for Ryuzi's own hosts (product-parity/D19, ADR 0076). | chunk-z0vtgbmd.js: "{"ctrl+]":"app:openArtifact"}" | deferred: server and web-app phase |
| **R70** | `/wellbeing`, which this build registers with `isEnabled:()=>!1`, so that no user or script can reach it. | chunk-apeq4vjx.js: "name:"wellbeing",aliases:["breaks","break-reminder","downtime"]" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R71** | The deprecated `keybindingFlavor` setting, which has no effect. | chunk-w5hzhzjk.js: "Deprecated: no longer has any effect." | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R72** | Internal switches of the renderer, the composer and the idle notice that change no behaviour a user or a script can observe: the away countdown and timeout, the early-key, layout and lone-key guards, in-place and plain deltas, forced synchronized output, the launch composer, menu lanes, the hover rest, keybinding fixes and the file-progress mascot (`clawdFileProgressEnabled`). | chunk-w5hzhzjk.js: ",clawdFileProgressEnabled:()=>M().optional().describe("@internal Whether to show Clawd, Claude Code's mascot, " | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R73** | `/powerup` teaches available features in animated and interactive lessons. `RYUZI_POWERUP_ONBOARDING` repeats onboarding and offers the tour through a hidden banner notice or a separate step. | chunk-apeq4vjx.js: "name:"powerup""; `tests/fixtures/terminal/powerup-120x40.json` | in |
| **R74** | On a wide screen a diff sidebar opens beside the transcript, and `diffSidebarOpen` keeps whether the user left it open or closed. | chunk-knvn4k26.js: "let n=_e().diffSidebarOpen;if(n===!1)return!1;return t>=(n===!0?zwe:bNn)" | in |
| **R75** | The prompt, menu pointer and other terminal glyphs use the reference fallbacks when the environment does not identify a Unicode terminal. | chunk-7efwbsvy.js: "We.pointer"; `tests/fixtures/terminal/terminal-setup-120x40.json` | in |
| **R76** | A submitted command echo ends its background one cell after the text where recorded. Full-width echoes retain their background across the row. | chunk-95501bc6.js: "userMessageBackground"; `tests/fixtures/terminal/prompt-bar-colour-120x40.json` | in |
| **R77** | The row above the composer (row 35 at 120x40) shows effort and key notices for their recorded lifetimes and restores the effort indicator when a key notice ends. | chunk-7efwbsvy.js: "/effort"; `tests/fixtures/terminal/prompt-bar-colour-120x40.json` | in |
| **R78** | On Enter the composer cleans invisible characters from the prompt and pasted text, preserving the script exceptions. It reports removals and holds the cleaned draft for review when required. An empty result sends nothing. | chunk-7efwbsvy.js: "prompt-invisible-removed", chunk-19h2agpx.js: "function DFn", chunk-sgwgm3b0.js: "Removed 1 invisible character" | in |
| **R79** | The grouped tool row classifies Bash commands by what they do. A command that only reads or searches contributes to the read or search count. | chunk-apeq4vjx.js: "isSearchOrReadCommand(e)", chunk-d6s07s7y.js: "shell command" | in |
| **R80** | In fullscreen a click opens an expandable tool result or grouped row in place and another closes it. | chunk-95501bc6.js: "function Xx" (click); chunk-95501bc6.js: "onItemClick:xw,isItemClickable:Cs,isItemExpanded:ki" (sE); `tests/fixtures/terminal/result-clicks-120x40.json`; `tests/fixtures/terminal/result-kinds-120x40.json` | in |
| **R81** | In fullscreen a click in the draft moves the cursor to the corresponding position in the text. | chunk-7efwbsvy.js: "onClick:O1" (ZRt); chunk-7efwbsvy.js: "aXe.getTypingOffset" (Jk); `tests/fixtures/terminal/screen-selection-120x40.json` | in |
| **R82** | Outside screen-reader mode, the terminal draws supported Mermaid fences in replies in fullscreen and classic, while screen-reader mode keeps the original source and the next Turn sends the original reply to the Provider in all modes. | chunk-916hpqcv.js: "renderMermaid:()=>xe,withDiagrams:()=>Fe" (Ke, ae, Vm in chunk-74vjqhew.js); `tests/fixtures/terminal/mermaid-fences-120x40.json`; [Mermaid fences](research/mermaid-fences.md), sections 1, 2 and 7 | in; Deviates: ADR 0090 |
| **R83** | An unsupported, malformed, unfinished or over-limit Mermaid fence stays in the ordinary reply renderer with the surrounding paragraphs and other fences in order. | chunk-916hpqcv.js: "var Xe=20000,je=300" (Ke, Fe, xe, Ue, qe); `tests/fixtures/terminal/mermaid-fences-120x40.json`; [Mermaid fences](research/mermaid-fences.md), sections 1 and 3 | in |
| **R84** | A supported flowchart shows its labelled boxes, edge styles, arrows, return paths and subgraph summaries in the recorded order and spacing. | chunk-916hpqcv.js: "function Ft" (Ie, Re, O, _e); `tests/fixtures/terminal/mermaid-fences-120x40.json`; [Mermaid fences](research/mermaid-fences.md), sections 1 and 4 | in |
| **R85** | A supported sequence diagram shows its participants, lifelines, messages, notes, numbering and frame rules in the recorded order and spacing. | chunk-916hpqcv.js: "function He" (Ge, Bt, Dt, Ct, Te); `tests/fixtures/terminal/mermaid-fences-120x40.json`; [Mermaid fences](research/mermaid-fences.md), sections 1 and 5 | in |
| **R86** | The terminal fits each drawing to the conversation columns less the reply margin and fence indent, shows its dim kind label and keeps source when the drawing does not fit. | chunk-916hpqcv.js: "Xt=2,qe=60000" (Ke, Fe, xe, _e, He, Pt in chunk-8ztk2q1k.js and mr in chunk-jqy333nh.js); `tests/fixtures/terminal/mermaid-fences-120x40.json`; [Mermaid fences](research/mermaid-fences.md), sections 1 and 3–5 | in |
| **R87** | Every dialog, picker and panel writes the keys of its hints in lower case, such as `enter to confirm` and `esc to cancel`. | changelog 2.1.341: "Changed key hints in dialogs to lower case, such as `enter to confirm`" | in |
| **R88** | In fullscreen an open dialog dims the transcript behind it, and `CLAUDE_CODE_DIM_BEHIND_DIALOGS=0` turns this off. | changelog 2.1.353: "Changed dialogs such as `/model` to dim the transcript in fullscreen" | in; Deviates: ADR 0106 |
| **R89** | In fullscreen a pointer that rests on a link shows the link's address. | changelog 2.1.353: "Added tooltips that show a link's address on hover in fullscreen" | in; Deviates: ADR 0106 |
| **R90** | In fullscreen a table or a code block wider than the screen scrolls sideways with the mouse, and `CLAUDE_CODE_HORIZONTAL_SCROLL=0` wraps it. | changelog 2.1.354: "Added horizontal scrolling with the mouse for wide tables and code blocks in fullscreen" | in; Deviates: ADR 0106 |
| **R91** | The Session's task list stands under the spinner during a Turn and above the composer after it, with each task's mark and a count, and Ctrl+T hides and shows it. | chunk-7efwbsvy.js: ""app:toggleTodos","Global","ctrl+t""; `tests/fixtures/terminal/task-list-120x40.json` | in |
| **R92** | In iTerm2, Ghostty and kitty a sent picture shows as a thumbnail in the fullscreen transcript, a click enlarges it, and `CLAUDE_CODE_IMAGE_THUMBNAILS=0` turns it off (product-parity/D16). | changelog 2.1.353: "Added image thumbnails to the fullscreen transcript in Ghostty and kitty"; changelog 2.1.354: "Added image thumbnails to the fullscreen transcript in iTerm2 3.7.9 and later" | deferred: further platforms phase |
| **R93** | In Ghostty, kitty and foot the mouse pointer is a hand over buttons and links in fullscreen (product-parity/D16). | changelog 2.1.353: "Added a hand pointer over buttons and links in fullscreen" | deferred: further platforms phase |
| **R94** | With `prefersReducedMotion` unset, most animations rest when the system asks for reduced motion, on macOS and on Linux with GNOME (product-parity/D16). | changelog 2.1.353: "hold still when your Mac's Reduce Motion setting is on"; changelog 2.1.354: "hold still on Linux when GNOME is set to reduce motion" | deferred: further platforms phase |

Acceptance examples:

- R41: Given a draft `one` at 120x40 in the fullscreen renderer, when the user types Ctrl+J and `two`, then the draft holds two rows and the cursor sits after `two`, as `tests/fixtures/terminal/composer-editing-120x40.json` records.
- R42: Given an empty draft, when a paste of more than 800 characters arrives, then the draft holds `[Pasted text #1 +N lines]` and the paste hint, and Enter sends the whole pasted text.
- R59: Given an empty draft, when the user presses Ctrl+C once, then the footer shows `Press Ctrl-C again to exit`, and a second Ctrl+C within the window exits with the terminal restored.
- R61: Given a launch in the fullscreen renderer at 80x24, when it is killed, then the console modes equal those before the launch, as `tests/fixtures/terminal/console-mode-ctrld-and-kill-80x24.json` records.
- R45: Given three prompts in the history, when the user presses Ctrl+R and types a word of the second, then the search shows the second prompt, and Enter runs it, as `tests/fixtures/terminal/composer-history-search-120x40.json` records.
- R57: Given the Chat context focused, when the user presses Meta+P, then the Model picker opens (its effect is F04's) and nothing is typed into the draft.

Notes on the rows:

- R57 owns the default key of every action in its context, and R58 owns the keybindings file. An action whose effect is another family's subject (the Model picker and effort keys of F04, the mode cycling and the diff dialog of F08, the agents view, the task list and the background key of F12, the plugin dialog of F10, the message selector of F06, the command menu of F03) keeps its key here, and the effect is cited from that family.
- R65 owns the question dialog's screen. The AskUserQuestion tool and its inputs belong to F08.
- R67 owns the composer's shell mode. The Bash execution it starts belongs to F08.
- The spinner (R24) and the completion row (R26) show on the screen what F01's records carry in stream-json; F02 owns only the screen rows.
- The environment variables of this family are read under Ryuzi's own names, as ADR 0004 maps them; the reference's names are listed in the surface list.

## Current state

[ledger.md](ledger.md) holds the state of each row. In short:

- The screen, its two renderers, the header, the composer, the keybinding table with the keybindings file, the themes, Vim mode, history search, the stash, undo, image paste, notifications and the screen-reader output are built. They are compared with the recordings under `tests/fixtures/terminal/` by the terminal tests under `apps/cli/tests/` and the unit tests under `apps/cli/src/adapters/input/tui/`.
- Not built are brief mode (R19), whose ticket waits for f08-actions-and-tools/22, and what R87 to R91 name. The diff sidebar (R74) is built, with the gaps its row names.
- The verbatim register part of this family is [research/register.md](research/register.md), and the interaction contract part is [research/interaction-contract.md](research/interaction-contract.md).

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- The comparison terminal is conhost under `tools/conpty-capture/` until the Windows Terminal certification (ADR 0001, product-parity/D33). No AS2 result before it is a Windows Terminal result.
- The reference's default renderer is fullscreen (ADR 0030).

## Approaches considered

1. **One row per observable capability, with the keybinding actions owned through the rows of the features they serve and a default-key row for the rest (chosen).** The 187 actions of 2.1.337 and the three that 2.1.358 adds are listed one by one in the surface list. An action that is a composer or screen feature (history search, stash, undo, scrolling, selection) points to that feature's row; the others point to R57, which owns their default keys.
2. One row per keybinding action. Rejected: 187 rows that differ only in a key, and tickets that cut the key table 187 ways.
3. Leaving each action to the family of its effect. Rejected: keybindings and their actions are F02's subject, F02 comes before every family whose effect an action triggers, and the key table and its contexts are one mechanism.

## Design

### Ownership in this family

- Every keybinding action belongs to F02, because keybindings and their actions are F02's subject and F02 comes before the families whose effects they trigger (product-parity R6). The effect of an action belongs to the family of its subject.
- A setting key or environment variable belongs to F02 when its effect is the screen's form: layout, colour, animation, keys, notifications or the terminal's state. A key that switches on another family's feature belongs to that family, even when the feature is drawn on the screen (for example `showThinkingSummaries`, F05).
- The question dialog's screen (R65) is F02's. The AskUserQuestion tool is F08's (product-parity, the tool rule).
- The composer's shell mode (R67) is F02's. The Bash tool it runs is F08's.
- `/copy` and clipboard transport belong to F13. F02 owns selection and `copyOnSelect` (R22). F05 owns `/btw`.
- Under D13, F02 owns `--ax-screen-reader` (R40), `--prefill` and `--prefill-b64` (R51), and `--brief` with `RYUZI_BRIEF` (R19). F01 owns message subtypes and stream records.

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F02 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- A command Ryuzi lists but does not run (such as `/statusline`) leaves the draft and the screen unchanged on Enter until its row is delivered. The reference runs it; the ledger row states the gap.
- A setting key Ryuzi knows only by name is ignored, not refused, until its row is delivered.
- A key the reference binds and Ryuzi does not is passed to the draft or ignored as Ryuzi does today; the ledger row of R57 states the gap.
- A fixture that records a case no Ryuzi test compares leaves its row `partial` or `measured`, with the fixture named in the gap.
- A screen row that depends on conhost's cell counting rather than the reference's (ADR 0051) is compared again in Windows Terminal at the certification.

## Testing decisions

- The seam is AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001).
- Settings and files that a key or command writes (the theme, the keybindings file, the renderer setting) are also observed at AS4, through the profile after exit.
- Accessible output (R40) is checked separately from the decorated screen, as the family's distinguishing observation asks.
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 26 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 26.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | Every keybinding action is an F02 item; its effect belongs to the family of its subject | F02 owns all; each action goes to the family of its effect | F02 owns all | agent's call |
| D2 | The 187 actions point to the rows of the features they serve, and the rest to one default-key row (R57) | feature rows and one default row; one row per context; one row per action | feature rows and one default row | agent's call |
| D3 | A keybinding action is written as the reference writes it, `<context>:<action>` with a lowercase context (`chat:submit`), which is how the reference names it in its action list (product-parity/D42); the root spec's example cell `Chat:submit` differs and is reported, not changed here (the orchestrator's ruling under the owner's delegation) | as written; the capitalized context of the binding blocks | as written | agent's call |
| D4 | Mobile push notifications (R36), the feedback survey (R39), push-to-talk (R68) and cloud artifacts (R69) are `deferred: server and web-app phase` under product-parity/D5 and product-parity/D19 | deferred; in; not-copied | deferred | agent's call |
| D5 | `/wellbeing` (R70), registered with `isEnabled:()=>!1`, and the deprecated `keybindingFlavor` (R71), which has no effect, are withdrawn as not applicable (product-parity/D23, product-parity/D46) | withdrawn; in | withdrawn | agent's call |
| D6 | The rows below a combining-mark header (R11) carry `Deviates: ADR 0051` | mark it; leave `in` | mark it | agent's call |
| D7 | The question dialog's screen (R65) is F02's and the AskUserQuestion tool F08's | split; all F08 | split | agent's call |
| D8 | The composer's shell mode (R67) is F02's and the Bash tool it runs F08's | split; all F08 | split | agent's call |
| D9 | F02's environment variables are the names of the two env-var searches whose effect is the screen, the renderer, colours, the terminal's identity, accessibility, the editor or screen diagnostics; the terminal identity variables share one row (R64) | this reading; every name read one by one | this reading | agent's call |
| D10 | A setting key that switches on another family's feature belongs to that family even when the feature is drawn (`showThinkingSummaries` to F05, `todoFeatureEnabled` to F12) | that family; F02 because the screen draws it | that family | agent's call |
| D11 | `--ax-screen-reader`, `--prefill`, `--prefill-b64` and `--brief` are root options and F01's items; R40, R51 and R19 own the screen and draft behaviour they start (the orchestrator's ruling under the owner's delegation); replaced by D13 | F01; F02 | F01 | agent's call |
| D12 | The screen diagnostic variables (R66) are `in`, because each has an effect a user can observe (a log file, a recording, an early exit) | in; not-copied under product-parity/D23 | in | agent's call |
| D13 | The root options `--ax-screen-reader`, `--prefill`, `--prefill-b64` and `--brief` are F02's items under R40, R51 and R19, because product-parity R6 and D47 give a root option to the family of its effect (the final review of the docs-restructure-parity-audit plan); this replaces D11 | F02; F01 | F02 | agent's call |
| D14 | Omit `$schema` and `$docs` from the keybindings template until Ryuzi has addresses of its own (ADR 0003). Accept and ignore both on read. An empty schema breaks editor lookup and an empty documentation link tells the reader nothing. | omit both or write empty strings | omit both | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D15 | Keep `/brief` out of the command list. In chunk-q16xncwp.js `tengu_kairos_brief_config.enable_slash_command` defaults to false. The same rule excludes the hosted timestamp toggle and extra stamps (R23). | follow the offline gates or force them on | follow the offline gates | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D16 | Pass all recorded status-line stdin members with available data. Include Provider usage windows in `rate_limits`. Omit vendor-only data and identify each omission in 30, fixture `coverage` and R27. | preserve available data or invent hosted values | preserve available data | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D17 | Omit the `subagentStatusLine` deprecation notice. Ryuzi has no mods replacement and no planned removal. | omit or reproduce the warning | omit | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D18 | Teach only available features in `/powerup`. Omit unavailable rows or whole lessons until supported, count the lessons shown and use the current Provider’s Models (ADR 0003). | adapt the lessons or advertise unavailable features | adapt the lessons | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D19 | Run upstream highlight.js 11.11.2, minified as published, in QuickJS through `rquickjs` with the 186 shared grammars for R4 ([ADR 0085](../../adr/0085-run-highlight-js-in-quickjs.md)). | QuickJS, Boa, a Rust port, the reference bundle, V8 or a different Rust highlighter | QuickJS | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D20 | R38 follows the recorded absence of nudges in build 2.1.337. | recorded rows or the settings descriptions | recorded rows | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D21 | R58 follows the recorded overrides of Ctrl+C and Ctrl+D despite the reserved-key diagnostics. R59 describes the defaults. | honour the binding or ignore it | honour the binding | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D22 | Resolve IANA `timeZone` names for both clocks with `jiff` and a bundled database ([ADR 0086](../../adr/0086-resolve-iana-time-zones-with-jiff.md)). | bundle the rules, rely on the host or keep two special cases | bundle the rules | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D23 | Separate the display variable (R54) from cleaning on Enter (R78). Only the latter changes submitted text. | clean on Enter or change text when revealing characters | clean on Enter | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D24 | R34 keeps the recorded absence of graphics in the composer and transcript. F10 owns the plugin component’s `Image` element and its protocol switch under product-parity R6. Omit the progress mascot under ADR 0003. | give graphics to the plugin feature or implement them for pasted images | plugin feature only | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D25 | R43 keeps chips in the main draft. Focus Attachments in the select option’s text input on the R65 screen. | a composer row or option-local selection | option-local selection | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D26 | F02 owns the grouped summary (R79) beside the individual tool rows (R15). F08 retains Bash execution and permissions. | classify for display or change tool execution | classify for display | the orchestrator's ruling under the owner's delegation, 2026-12-20 |
| D27 | Plan drawing Mermaid code fences (R82) at the owner's request of 2026-12-21 although the reference source defaults `tengu_mermaid_mod` to off. The spike determines how far the feature goes. | investigate the conditional switch or treat the feature as unreachable under product-parity/D46 | plan the drawing and establish its reach in the spike | the orchestrator's ruling under the owner's delegation, 2026-12-21 |
| D28 | Following the owner's request in D27, draw supported Mermaid fences in replies wherever `seed-*` draws them in fullscreen and classic. Keep source in screen-reader mode and whenever the enabled reference does, including unsupported, malformed, unfinished or over-limit fences and drawings that do not fit. For a drawable fence a new Ryuzi Session shows a diagram where the reference's fresh profile (`default-*`) shows source. Retain both recordings and test against `seed-*` and both reader arms. A script reached the drawing, so product-parity/D23 and product-parity/D46 do not apply. Ryuzi has no remote switches and the reference offers no local Mermaid control. Add no command, setting, variable or remote switch. [ADR 0090](../../adr/0090-draw-mermaid-code-fences-as-the-reference-does-with-its-switch-on.md) records the difference. | follow the enabled behaviour, offer a local opt-in off by default or never draw | follow the enabled behaviour ([Mermaid fences](research/mermaid-fences.md), section 7) | the orchestrator's ruling under the owner's delegation, 2026-12-21 |
| D29 | R88 to R90, R54, R57 and R35 hold for every Provider, although the changelog leaves them out for third-party Providers, for some clouds or for accounts other than the vendor's. Access to any Provider is the one intended difference (product-parity/D1), and a screen that changed with the Model would surprise the user of a Combo. The variable or the setting of each entry turns it off | on for every Provider; only with an Anthropic Model; off until the variable turns it on | on for every Provider | agent's call; the owner confirmed it (D34) |
| D30 | R13, R21, R22, R35, R40, R46, R47, R54, R57, R59, R69 and R87 to R90 follow the changelog of 2.1.339 to 2.1.354 (product-parity/D50). Lower-case hints are a row of their own, because they hold in the dialogs of every family and the dialogs' form is F02's | follow the changelog; keep 2.1.337 | follow the changelog | agent's call |
| D31 | R91 names the drawn task list, which `task-list-120x40.json` records and no row held. The list itself and its tools are F12's (f12/R37) | a row in F02; a row in F12 | a row in F02 | agent's call |
| D32 | The thumbnails, the hand pointer and the system's reduce motion concern terminals of macOS and Linux only, so they wait for the further platforms phase (product-parity/D16) | deferred; in | deferred | agent's call |
| D33 | The pull request badge of R30 is built as the reference has it, on by default and asked through the user's `gh`. Product-parity/D3 settles what ticket 32 had left to the owner | as the reference; off by default; leave it out | as the reference | agent's call; the owner confirmed it (D34) |
| D34 | Owner ruling, 2027-01-01. A screen feature that the reference leaves out for third-party Providers, or offers to some accounts only, is on for every Provider, and the variable or setting that the reference has for it turns it off (D29, [ADR 0106](../../adr/0106-offer-a-feature-for-every-provider-where-the-reference-leaves-some-out.md)). The pull request badge is on by default, as in the reference, and `prStatusFooterEnabled` turns it off (D33) | on for every Provider, and the badge as the reference; only with an Anthropic Model; off until a setting turns it on | on for every Provider, and the badge as the reference | user |
| D35 | R41 names Alt+Y, which the composer of 2.1.337 binds to the older texts of its kill buffer (chunk-vd2jpngb.js, chunk-ph6xccwn.js), and R24 the effort beside the words for thinking (chunk-7n4mfxe1.js). No row held either, and Ryuzi has neither | parts of R24 and R41; rows of their own | parts of R24 and R41 | agent's call |
| D36 | While the reference offers a newer Model than the saved one ("Press `{key}` to make {to} your default.", chunk-95501bc6.js), Ctrl+Y on an empty draft takes the offer (`chat:defaultToNewerModel`). Whether Ryuzi makes such an offer is F04's subject, and f04/R73 is withdrawn, because the offer stands behind a flag of the vendor that nobody can turn on. So Ctrl+Y always reaches the draft, and R41 has no gap for it | leave it to F04; a row in F02 | leave it to F04 | agent's call |
| D37 | R55 also says what a prompt that is sent at once does to a running call. 2.1.337 moves the call to the background and keeps the Turn (chunk-debmregp.js, `ie`; the switch `tengu_velvet_panda` is on by default), and 2.1.345 and 2.1.347 repair faults of it. No row held it, and Ryuzi stops the Turn | a part of R55; leave it out | a part of R55 | agent's call |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 26).

## Out of scope

- The effect of a keybinding action whose subject is another family's (Notes on the rows).
- The command menu, the help panel and @ mentions: F03.
- The stream-json records the screen also draws: F01.
- The trust dialog, the settings dialogs and their errors: F09.
- Ryuzi-only commands and keys (`/connect`, Combos in `/model`, `--yolo`): their families own them.

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md); interaction contract part: [research/interaction-contract.md](research/interaction-contract.md)
- ADRs: [0001](../../adr/0001-parity-contract.md), [0004](../../adr/0004-own-profile-and-environment-namespace.md), [0030](../../adr/0030-close-p03s-m1-scope-in-the-default-renderer.md), [0051](../../adr/0051-keep-absolute-rows-below-a-combining-header-on-conhost.md), [0082](../../adr/0082-write-ryuzis-own-glyph-in-the-terminal-title.md), [0090](../../adr/0090-draw-mermaid-code-fences-as-the-reference-does-with-its-switch-on.md), [0106](../../adr/0106-offer-a-feature-for-every-provider-where-the-reference-leaves-some-out.md)
