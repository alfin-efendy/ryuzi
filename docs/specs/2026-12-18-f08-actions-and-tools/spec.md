---
title: "F08 Actions and tools: the built-in tools and their inputs, permission prompts and modes, diffs and checkpoints, and the sandbox"
spec_id: f08-actions-and-tools
status: in-progress
size: standard
created: 2026-12-18
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:3ec508feaf698f711428f4af0afe03196b78e01c9229fafbd0fe19999ec27bc8"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F08 Actions and tools: the built-in tools and their inputs, permission prompts and modes, diffs and checkpoints, and the sandbox

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F08: the built-in tools and their input keys, the permission prompts and the permission modes, plan mode, diffs and file checkpoints, and the sandbox. Each capability is one requirement row with its reference evidence and its scope. The state of each row (delivered, partial, measured or unmeasured) and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As the person responsible for a workspace, I can approve a particular Action, refuse it or interrupt it." Its distinguishing observation: "See the target before execution. Compare actual files/processes and the correlated result on approval, denial, changed arguments and cancellation. Text supplied by a tool cannot grant new authority."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic".

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids and paths of the verbatim register part.

## Goals, non-goals, anti-goals

- Goal: every F08 item the extraction method of the root spec returns is owned by one row here.
- Goal: the person responsible for a workspace can tell from the ledger which tools, prompts and modes Ryuzi matches today.
- Non-goal: closing a gap or measuring the reference again. Rows without a measurement stay `unmeasured`.
- Non-goal: the permission rules, their sources and the added directories. They are F09's subject; this family owns the prompt that asks and the mode that decides.
- Anti-goal: an Action that runs without the decision the reference would ask for. A tool Ryuzi offers asks, denies or runs exactly where the reference does.

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | The Bash tool runs `command` with its `description`, `timeout` and `run_in_background` inputs and returns the recorded result texts: stdout, then stderr, and `Exit code <n>` for a nonzero exit; on Windows a command reaches Git Bash with the backslashes it was written with. | chunk-apeq4vjx.js: "searchHint:"execute shell commands""; research/register.md, the Bash failures rows; changelog 2.1.340: "Changed how Bash commands treat backslashes, to match Git Bash" | in |
| **R2** | A Bash `timeout` defaults to 120000 ms, is capped at the maximum that `BASH_DEFAULT_TIMEOUT_MS` and `BASH_MAX_TIMEOUT_MS` set, and a command that reaches it is ended with exit code 143 and "Command timed out after <n>s", or moved to the background where the reference moves it; a command that begins with a long `sleep` runs, and moves at its timeout or when the user sends a message. | chunk-apeq4vjx.js: "Command did not complete within its ${le}s timeout and was m"; research/register.md, the Bash process control rows; changelog 2.1.349: "Changed commands with a long `sleep` to run instead of being blocked" | in |
| **R3** | A successful command's output over the limit (30000 characters, or what `BASH_MAX_OUTPUT_LENGTH` or `bashOutputMaxChars` sets, clamped to 4000 to 128000) is saved to the profile and replaced by a preview that names the file. | chunk-w5hzhzjk.js: "How many characters of a successful Bash or PowerShell command's output Claude receives inline" | in |
| **R4** | `run_in_background` and ctrl+b move a running command to the background at once, with `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` as its limit there. | chunk-gw03y702.js: "BASH_DEFAULT_BACKGROUND_TIMEOUT_MS:()=>lN"; research/register.md, the Bash process control rows | in |
| **R5** | The shell the Bash tool starts follows `CLAUDE_CODE_SHELL`, `CLAUDE_CODE_SHELL_PREFIX`, `CLAUDE_CODE_GIT_BASH_PATH`, `CLAUDE_ENV_FILE`, the working-directory and launcher variables, and `disableWindowsBashCommandSplit`. `AI_AGENT` names the product to each program that it starts. | chunk-gw03y702.js: "CLAUDE_CODE_SHELL:()=>ZU,CLAUDE_CODE_SHELL_PREFIX:()=>JU" | in; Deviates: ADR 0050 |
| **R6** | With `bashEditDiffEnabled` or `CLAUDE_CODE_BASH_EDIT_DIFF`, the Bash tool shows a diff of the files a command changed. | chunk-w5hzhzjk.js: "Whether the Bash tool shows a diff of the files a Bash command changed" | in |
| **R7** | A removal that could destroy more than it names is refused or asked about in every permission mode and behind every allow rule, with the removal-prompt variables applied: the workspace and the folders above it, the home folder, a system folder, a whole drive, or a target that the command does not show. A move aimed at the workspace, its parent or its siblings is decided as recorded. | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_DANGEROUS_RM_TIMEOUT:()=>Te"; research/register.md, the workspace removal commands row; chunk-apeq4vjx.js: "the target is the output of a command substitution"; changelog 2.1.348: "Added a check that refuses an `rm` of your home folder" | in |
| **R8** | A Bash command is allowed, asked about or denied by its shape: read-only commands, operators, redirections and paths outside the working directories decide as recorded. `git status`, `git diff` and `git log` ask where only a folder inside the repository is trusted. | chunk-apeq4vjx.js: "searchHint:"execute shell commands""; research/register.md, the Bash in the default mode rows; chunk-mz6s318q.js: "H7e="Read-only command is allowed""; changelog 2.1.349: "where you trust only a folder inside the repository" | in |
| **R9** | `CLAUDE_CODE_TOOL_MEMORY_LIMIT` and `CLAUDE_CODE_TOOL_MEMORY_CGROUP_EXCLUDE` limit the memory of a tool's process through a control group (product-parity/D16). | chunk-gw03y702.js: "CLAUDE_CODE_TOOL_MEMORY_LIMIT:()=>LN" | deferred: further platforms phase |
| **R10** | With `CLAUDE_CODE_USE_POWERSHELL_TOOL`, the PowerShell tool runs a PowerShell command with Bash's inputs, asks with its "PowerShell command" prompt, and follows the PowerShell variables. | chunk-38kgbnz8.js: "searchHint:"execute Windows PowerShell commands"" | in |
| **R11** | The Read tool reads a file, an image, a PDF (by `pages`) or a notebook from `file_path` at `offset` and `limit`, with `allow_large` and the read limit variables. | chunk-apeq4vjx.js: "searchHint:"read files, images, PDFs, notebooks""; research/register.md, the Read rows | in; Deviates: ADR 0095 |
| **R12** | The Edit tool replaces `old_string` with `new_string` (all of them with `replace_all`), checks its input before the permission check, refuses a stale or unread file as recorded, and keeps the line ending of every line it does not change. | chunk-apeq4vjx.js: "searchHint:"modify file contents in place""; research/register.md, the Edit failures rows; changelog 2.1.339: "Fixed Edit rewriting every line ending in files that mix CRLF" | in |
| **R13** | The Write tool creates or overwrites `file_path` with `content`, with the read-first rule for an existing file. | chunk-apeq4vjx.js: "searchHint:"create or overwrite files""; research/register.md, the Write rows | in |
| **R14** | The Glob tool lists the files that match `pattern` under `path`, following the Glob variables for hidden files, ignore files and its timeout. | chunk-apeq4vjx.js: "searchHint:"find files by name pattern or wildcard"" | in |
| **R15** | The Grep tool searches file contents with its 15 inputs and returns the recorded output modes, following the ripgrep and native-search variables. | chunk-apeq4vjx.js: "searchHint:"search file contents with regex (ripgrep)"" | in |
| **R16** | The NotebookEdit tool replaces, inserts or deletes a notebook cell, and leaves the other cells and the metadata unchanged. | chunk-gdz2eg6a.js: "searchHint:"edit Jupyter notebook cells (.ipynb)""; research/register.md, the NotebookEdit rows | in |
| **R17** | Once a language server has connected, the LSP tool answers definition, reference, symbol and hover operations. | chunk-706v46py.js: "searchHint:"code intelligence (definitions, references, symbols, hover)"" | in |
| **R18** | The WebFetch tool fetches `url`, answers `prompt` about the page from `offset`, follows the recorded redirect, size and cache limits and the WebFetch variables, and checks the domain before the request. | chunk-apeq4vjx.js: "searchHint:"fetch and extract content from a URL""; research/register.md, the WebFetch rows | in; Deviates: ADR 0042 |
| **R19** | The WebSearch tool searches the web for `query` within `allowed_domains` and `blocked_domains` and returns its sources, following the web search variables. | chunk-706v46py.js: "searchHint:"search the web for current information""; research/register.md, the WebSearch rows | in; Deviates: ADR 0057, ADR 0053 |
| **R20** | The AskUserQuestion tool shows one to four questions with options and a `Type something else` row, returns the answers with the call's id, and follows `askUserQuestionTimeout` and the question variables. Text typed on any option is the answer in the user's own words, or the note of an option chosen after it. Escape moves it to the composer. The calls that stand after the question in the same reply do not run. An option with `preview` is refused. The preview format variable is f02/R65's. | chunk-8a0csnnw.js: "searchHint:"prompt the user with a multiple-choice question""; research/register.md, the AskUserQuestion rows; changelog 2.1.339: "type on any option to answer in your own words"; changelog 2.1.345: "other actions that it had planned in the same reply no longer run" | in |
| **R21** | The TodoWrite tool replaces the Session's checklist of `todos` and shows it, offered in place of the task tools when `CLAUDE_CODE_ENABLE_TASKS` is false, where `CLAUDE_CODE_ENABLE_TODO_TOOLS`, the Model and `todoFeatureEnabled` allow. | chunk-706v46py.js: "searchHint:"manage the session task checklist"" | in |
| **R22** | Deferred tools are offered by name and loaded through the ToolSearch tool (`select:` lookups and keyword searches, `max_results`), following the tool search variables. | chunk-mhtjeqr1.js: "Reserved placeholder that keeps deferred tool loading active; never call this tool." | in; Deviates: ADR 0058 |
| **R23** | `--tools` sets which built-in tools a Session offers. | chunk-ht86dyvc.js: ".option("--tools <tools...>"" | in |
| **R24** | Tool calls of one reply run at the same time where the tool is read-only for that input, up to `CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY`. | chunk-gw03y702.js: "CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY:()=>PM" | in |
| **R25** | A tool call's input is conformed to the tool's schema (members in schema order, defaults added) before its decision and its records. | chunk-apeq4vjx.js: "searchHint:"execute shell commands""; research/register.md, the tool vocabulary paragraph | in |
| **R26** | Plan mode: the EnterPlanMode and ExitPlanMode tools, `/plan`, the "Ready to code?" dialog with its choices and the feedback typed while "Yes" is selected, and `showClearContextOnPlanAccept`. | chunk-7efwbsvy.js: "title:"Ready to code?",subtitle:is?void 0:"Her"; research/register.md, the plan dialog rows; changelog 2.1.341: "if you start typing while "Yes" is selected, your words now go" | in; Deviates: ADR 0041 |
| **R27** | Plan files are named and placed as recorded, under `plansDirectory` when it is set, and ctrl+g opens the plan in the external editor. | chunk-w5hzhzjk.js: "Custom directory for plan files, relative to project root."; research/register.md, the ctrl+g and plan file names row | in |
| **R28** | `--plan-mode-instructions`, `--plan-mode-required` and its variable change plan mode's instructions and require it before implementation. | chunk-ht86dyvc.js: "new wi("--plan-mode-required","Require plan mode before implementation")"; changelog 2.1.345: "Claude now decides whether to use Explore and Plan agents" | in |
| **R29** | `--permission-mode` and the settings choose one of `default`, `acceptEdits`, `plan`, `dontAsk` and `bypassPermissions`, and each mode allows, asks or denies a call as recorded; `acceptEdits` asks before a `mv`, and `permissions.denyInsteadOfPrompting` denies what would ask. | chunk-ht86dyvc.js: "new wi("--permission-mode <mode>","Permission mode to use for the session")"; research/register.md, the dontAsk and bypassPermissions rows; chunk-w5hzhzjk.js: "Never wait for a person to answer a tool permission prompt"; changelog 2.1.340: "Changed accept edits mode to ask before every `mv`" | in; Deviates: ADR 0025 |
| **R30** | `--dangerously-skip-permissions` and `--allow-dangerously-skip-permissions` start or offer bypassPermissions after its dialog, which `skipDangerousModePermissionPrompt` records as accepted. | chunk-ht86dyvc.js: ".option("--dangerously-skip-permissions"" | in |
| **R31** | Shift+Tab cycles the permission modes in the composer, and the footer names the active mode with the recorded notices. | chunk-z0vtgbmd.js: ""chat:cycleMode""; research/register.md, the mode cycle rows | in |
| **R32** | Auto mode: `--enable-auto-mode`, the `auto-mode` subcommands, `/auto-mode-setup`, `disableAutoMode`, the GitStatusCheck tool and the auto mode variables, the first item of the server and web-app phase (product-parity/D21). | chunk-sk23fbq3.js: "s.command("auto-mode").description("Inspect or reset auto mode configuration")" | deferred: server and web-app phase |
| **R33** | `--inherit-permission-mode` carries a parent Session's mode into a Session where nothing else sets one. | chunk-ht86dyvc.js: "Permission mode carried from a parent session, used only when nothing else configures one" | in |
| **R34** | In print mode, `--permission-prompt-tool` names a tool that answers permission prompts, and `--permission-prompts none` denies anything that would prompt. | chunk-ht86dyvc.js: "MCP tool to use for permission prompts (only works with --print)" | in |
| **R35** | The Bash prompt shows the command and its description, and the folder that a lone relative `rm -r` runs in, offers the recorded choices with digits, Tab to amend and a rule that can be edited, and runs, refuses or saves as chosen. | chunk-7efwbsvy.js: "children:"Do you want to proceed?"}"; research/register.md, the Bash prompt rows; changelog 2.1.353: "it shows the folder the command runs in" | in |
| **R36** | The file prompts (Create file, Overwrite file and Edit file with a diff preview, Read outside the working directories, Edit notebook) show their target and choices and act as recorded. | chunk-9mrg4cy5.js: "D="Overwrite file",b="overwrite""; research/register.md, the Edit and Write prompt rows | in |
| **R37** | The WebFetch and WebSearch prompts name the host or query, offer the recorded choices, and send nothing before approval. | chunk-apeq4vjx.js: "searchHint:"fetch and extract content from a URL""; research/register.md, the WebFetch and WebSearch choices row | in; Deviates: ADR 0053 |
| **R38** | Several pending calls are answered one prompt at a time: No refuses the call it answers and is told to the Model for that call alone, Escape refuses as recorded, text pasted or typed in one go goes to the message, and a command queued behind a prompt waits. | chunk-7efwbsvy.js: "children:"Do you want to proceed?"}"; research/register.md, the pending Write rows; changelog 2.1.353: "Fixed Claude being told you refused every queued tool call"; changelog 2.1.339: "it now goes to your message" | in |
| **R39** | A prompt's folder choice grants the folder for the Session, announces it in the next request, and names the deepest existing folder of a target outside. | chunk-apeq4vjx.js: "searchHint:"read files, images, PDFs, notebooks""; research/register.md, the grants rows | in |
| **R40** | A refused call returns the recorded error result to the Model, in print mode where nobody can be asked included, and the journal records the refusal. | chunk-apeq4vjx.js: "searchHint:"execute shell commands""; research/register.md, the Bash with no hook or permission rule row | in |
| **R41** | A sub-agent's calls are decided by the launching Session's mode and prompts, as recorded for delegated Bash and Write. | chunk-g998fret.js: "searchHint:"delegate work to a subagent""; research/register.md, the sub-agent permission rows | in |
| **R42** | A prompt or a question waits while the composer holds an unsent message, and the screen shows "Waiting for permission…"; the Model is told when the user has not heard from it in a while, and `CLAUDE_CODE_USER_DIALOG_TIMEOUT_MS` ends a dialog. | chunk-7efwbsvy.js: ""Waiting for permission\u2026""; chunk-apeq4vjx.js: "The user hasn't heard from you in a while."; changelog 2.1.339: "wait while you have an unsent message: send, clear or stash it" | in |
| **R43** | A permission dialog forwarded to a remote client is parked for `dialogExpiry` or `CLAUDE_CODE_PARKED_PERMISSION_WAIT_MS` (product-parity/D5, ADR 0076). | chunk-w5hzhzjk.js: "dialogExpiry:()=>B(["60s","5m","10m","never"])" | deferred: server and web-app phase |
| **R44** | `/diff` shows the uncommitted changes and the diff of each Turn, inline or in a panel, with a tab for each repository of the Session; the copy a diff is computed in goes under `CLAUDE_CODE_DIFF_COPY_ROOT` when that is set. | chunk-apeq4vjx.js: "View uncommitted changes and per-turn diff"; changelog 2.1.352: "Added tabs to `/diff` for your session's repositories" | in |
| **R45** | Files are snapshotted before an edit so that a rewind can restore them, unless `fileCheckpointingEnabled` or the checkpoint variables turn it off. | chunk-w5hzhzjk.js: "Snapshot files before edits so /rewind can restore them." | in |
| **R46** | Where no sandbox can confine a command, `sandbox.enabled` gives a warning and `sandbox.failIfUnavailable` ends the run at its start. The other `sandbox` keys are checked and change nothing, Bash takes `dangerouslyDisableSandbox` without an effect, and `/sandbox` and the `sandbox` subcommands answer that there is no sandbox. | chunk-w5hzhzjk.js: "Exit with an error at startup if sandbox.enabled is true but the sandbox cannot start"; chunk-jweyq8hm.js: "Refusing to start without a working sandbox (see sandbox.failIfUnavailable)."; chunk-hybd1cvr.js: "The Windows sandbox is not enabled on this build." | in; Deviates: ADR 0022 |
| **R47** | `/sandbox` shows the sandbox posture and changes it (product-parity/D52). | chunk-apeq4vjx.js: "name:"sandbox",get description(){let e=Oe.isSandboxingEnabled()" | deferred: after the first release |
| **R48** | The `sandbox` subcommands install, report and remove the Windows sandbox user and network filters, and `accept-program` lets a moved or newly installed program run (product-parity/D52). | chunk-sk23fbq3.js: "Install the Windows sandbox user and network filters." | deferred: after the first release |
| **R49** | `edit-sandbox-settings` applies one sandbox settings edit for an editor extension (product-parity/D17, ADR 0076). | chunk-gj0z18zb.js: "Apply one sandbox settings edit read as JSON from stdin" | deferred: server and web-app phase |
| **R50** | The StructuredOutput tool returns the final reply as the structured output that `--json-schema` asks for (f01/R22). | chunk-wvbg23tp.js: "searchHint:"return the final response as structured JSON"" | in |
| **R51** | The ReportFindings tool returns code-review findings as a structured list. | chunk-706v46py.js: "searchHint:"report code-review findings as a structured list"" | in |
| **R52** | The SendUserMessage and SendUserFile tools send the user a message or files, offered in brief mode (`--brief`, f01, or `CLAUDE_CODE_BRIEF`), under `CLAUDE_CODE_PEWTER_OWL_TOOL`, and for SendUserFile where attachments go by path; in brief mode a Turn ends only after SendUserMessage delivered the reply, a check that `DISABLE_BRIEF_MODE_STOP_HOOK` turns off. | chunk-epp9py4g.js: "searchHint:"deliver files (screenshots, reports, artifacts) to the user"" | in |
| **R53** | With REPL mode turned on (`CLAUDE_CODE_EXPERIMENTAL_CODE_MODE` and, in the shell, one Yes to its question), the REPL tool runs JavaScript that calls the other tools, and each of these calls is decided on its own. | chunk-ar95wx5w.js: "searchHint:"execute JavaScript with programmatic tool access"" | in; Deviates: ADR 0107 |
| **R54** | The Monitor tool's permission prompt shows the command to watch as a "Monitor command" and runs, refuses or saves as chosen; the Monitor tool itself is F12's. | chunk-7efwbsvy.js: "Monitor commands cannot safely reference" | in |
| **R55** | The EndConversation, WrapUp, SetGoal, GetGoal and PauseGoal tools, which only the vendor's feature flags turn on (product-parity/D46). | chunk-p7298pm7.js: "function ahs(){return S("tengu_propose_goal",!1)}" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R56** | Internal switches of the permission checks and the tools that change no behaviour a user or a script can observe: classifier variants and summaries, reply gates, response comparison, internal protections and the computer-use helper path. | chunk-gw03y702.js: "CLAUDE_CODE_ACT_DONT_REDERIVE:()=>Pn" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R57** | With the sandbox on, a command that reaches for a site nobody allowed fails at once, and a card asks after the Turn: Ctrl+X O allows the site for the Session, Ctrl+X Y always, and Ctrl+X D denies it. Paths of `sandbox.filesystem.ask` are asked about in the same place (product-parity/D52). | changelog 2.1.349: "a command to a site you haven't allowed now fails at once"; changelog 2.1.353: "Added `ctrl+x d` to deny a blocked site or command"; changelog 2.1.354: "Added `sandbox.filesystem.ask`" | deferred: after the first release |
| **R58** | On Windows, a Bash command asks before it writes, moves or deletes a shortcut (`.lnk`) or a system file, because Git Bash can follow it to another place. | changelog 2.1.341: "before they write, move or delete shortcuts (`.lnk`) and system files"; strings 2.1.358: "Git Bash can follow a .lnk, desktop.ini, Thumbs.db or very long name" | in |
| **R59** | A change to a protected file asks a person in every permission mode that the reference asks in, and behind a rule that allows every edit: the settings, skills and hooks folder, `.git`, `.vscode`, a shell start file and the others of its list. An edit of a plugin that was loaded from a local marketplace folder asks in the default mode and in acceptEdits. | chunk-jr8btpsj.js: "which is a sensitive file."; chunk-jr8btpsj.js: "W_i=[".git",".vscode",".idea",".claude",".husky""; changelog 2.1.339: "edits to a plugin loaded from a local marketplace folder to ask first" | in |
| **R60** | The Bash tool's commands see the functions, aliases, shell options and `PATH` that the user's own shell start file sets. | chunk-19h2agpx.js: "Looking for shell config file:"; changelog 2.1.348: "when a shell startup file, such as `.bash_profile`, changes directory" | in |
| **R61** | With the `sandbox` settings, Bash and PowerShell commands run confined: to the allowed files and sites, with the credentials hidden. `dangerouslyDisableSandbox` asks to run one outside, and the sandbox variables apply (product-parity/D52). | chunk-w5hzhzjk.js: "Run Bash commands inside the sandbox."; chunk-apeq4vjx.js: "Run outside of the sandbox" | deferred: after the first release |
| **R62** | Two variables say that the whole program runs inside a sandbox already: with `CLAUDE_CODE_SANDBOXED` the folder counts as trusted, and with `IS_SANDBOX` three overloads in a row do not end a Turn. | chunk-48dbct1s.js: "function TK(){if(r.CLAUDE_CODE_SANDBOXED)return!0"; chunk-apeq4vjx.js: "if(!r.IS_SANDBOX&&!e6e()&&!ls)throw" | in |

Acceptance examples:

- R1: Given `--allowedTools Bash` and a queued call whose command exits nonzero, when the print run ends, then the tool result is an error whose text starts with `Exit code <n>` followed by stdout and stderr, as `tests/fixtures/authorization/bash-failures-print.json` records.
- R2: Given `BASH_MAX_TIMEOUT_MS=2000` and a call with `timeout` 5000, when it runs, then the timeout used is 2000 ms, as `tests/fixtures/authorization/bash-process-control-print.json` records.
- R12: Given an Edit whose `old_string` is missing from the file, when the print run decides it, then the input error is returned before any permission check and the file is unchanged.
- R29: Given `--permission-mode dontAsk` and a Bash `mkdir`, when the call arrives, then it is denied without a prompt with the recorded text, as `tests/fixtures/authorization/dont-ask-and-bypass-print.json` records.
- R35: Given `--permission-mode default` and a Bash call, when the prompt is drawn and the user presses 4, then the call is refused and the command does not run.
- R40: Given no hook and no rule in a default-mode print run, when three Bash calls arrive, then each result has `is_error` true, `log.txt` and `sub` are not created, and the refusals are in `permission_denials`, as `tests/fixtures/authorization/bash-no-hook-baseline-print.json` records.

Notes on the rows:

- R1 to R25 own the tools and their input keys. The records a tool's progress or result produces are F01's (f01/R40 for `tool_progress`, f01/R33 for the permission records).
- R29 to R34 own the modes; the permission rules that a mode applies, their sources and the added directories are F09's.
- R41 owns the decision of a sub-agent's call; launching the sub-agent and the Agent tool are F12's.
- R45 owns the snapshot of a file before an edit; `/rewind` and the restore are F06's.
- R46 owns what Ryuzi does without a sandbox, also for the items that R47, R48 and R61 list: the surface list gives each item to the row that holds its full behaviour. The settings reader that skips a file with a refused value is F09's (f09/R9).
- R50 to R53 are the remaining built-in tools. The tools of background tasks, scheduling, worktrees, teams and workflows are F12's, the tool-server resource and refresh tools F11's, and the tools of the vendor's hosted services F14's (D2, D6). F08 still owns the permission prompt of every tool, such as the Monitor prompt (R54).
- R55 groups the tools that the reference registers but that only the vendor's feature flags turn on, so that no user or script can reach them (product-parity/D46, D13).

## Current state

The survey of 2026-12-17 traced 60 capabilities for F08 (notes in the run's research folder of the main checkout, `ref-f08.md` and its detail file). For F08:

- Ryuzi offers Bash, Read, Edit, Write, Glob, Grep, NotebookEdit, WebFetch, WebSearch, AskUserQuestion, EnterPlanMode, ExitPlanMode and ToolSearch, with the reference's input keys, except Bash's `dangerouslyDisableSandbox` and Read's `pages` (`crates/ryuzi-engine/src/application/tools/specs.rs`).
- The modes `default`, `acceptEdits`, `plan`, `dontAsk` and `bypassPermissions` are built, without auto mode (ADR 0025, ADR 0041). The Bash, file, notebook and web prompts are built and compared at 120x40 (`apps/cli/tests/terminal_shell.rs`, `apps/cli/tests/terminal_plan.rs`).
- Ryuzi has no PowerShell, LSP, TodoWrite, StructuredOutput, ReportFindings, SendUserMessage, SendUserFile or REPL tool, no Monitor prompt, no `/diff`, no sandbox, and reads none of the output-limit, checkpoint or tool search variables.
- The verbatim register part of this family is [research/register.md](research/register.md).

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- Bash's recorded limits: a default timeout of 120000 ms, a maximum of 600000 ms, and 30000 characters of output inline (`tests/fixtures/authorization/bash-process-control-print.json`).

## Approaches considered

1. **One row per tool or per prompt (chosen).** Each tool can be delivered and ticketed alone. The surface list still names every tool and input key.
2. One row per input key. Rejected: 141 rows that differ only in a name, and tickets that cut one tool many ways.
3. Keeping every tool in F08 by the root spec's tool rule, with the behaviour behind the worktree, schedule, workflow, team, tool-server and hosted tools cited from other families. Rejected under the run's ownership rule of 2026-12-18: where two subject columns could take an item, the column that names its subject specifically takes it (D2, D6). The root spec's tool rule still reads the other way; see `research/verification.md`.

## Design

### Ownership in this family

- The tools are the built-in tools the `tool` search returns, plus ToolSearch, which the reference's public tool list names without a `searchHint`, and the DeferredToolPlaceholder, except the tools whose subject another family's column names specifically (D2, D6): the Agent tool, the task tools and the tools of background tasks, scheduling, worktrees, teams and workflows (F12); the Skill tool (F10); the tool-server resource and refresh tools (F11); the tools of the vendor's hosted services (F14). The task tools are the tools whose name holds `Task` (D1).
- F08 owns the permission prompt of every tool, whichever family owns the tool (R54).
- A tool that the reference registers but that no user or script can turn on is withdrawn under product-parity/D46 (D13).
- Every input key of an F08 tool whose schema was read is an F08 item, written `<tool>.<key>`.
- F08's root options are those whose effect is a permission mode, a permission prompt, plan mode or the tool set: `--permission-mode`, `--dangerously-skip-permissions`, `--allow-dangerously-skip-permissions`, `--enable-auto-mode`, `--inherit-permission-mode`, `--permission-prompt-tool`, `--permission-prompts`, `--plan-mode-instructions`, `--plan-mode-required` and `--tools`. `--allowedTools`, `--disallowedTools` and `--add-dir` change permission rules and directories, F09's subject (D3).
- The keybinding actions, `permission:toggleDebug`, `confirm:*` and `diff:*` included, are F02's: F02's subject names keybindings and their actions, and F02 comes first (D4).
- `/permissions` (alias `/allowed-tools`) and `edit-permission-rules` manage permission rules, F09's subject. `/rewind` (aliases `/checkpoint`, `/undo`) and `--rewind-files` are F06's (D5).
- The hook events, `PermissionRequest` and `PermissionDenied` included, are F10's. The permission records and control subtypes are F01's and F11's.

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F08 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- A call to a tool Ryuzi does not offer gets the reference's "No such tool available" result; a tool's row stays open until the tool exists.
- A tool that the reference gates behind a variable or a setting (PowerShell, LSP, TodoWrite, REPL) is offered under the same gate; the gate is part of the row.
- A tool whose recorded schema is the only measurement (ReportFindings) is `measured` for its offer and `unmeasured` for its behaviour, and the gap says so.
- Text that a tool returns, a page WebFetch reads or a file Read returns cannot grant a permission; the decision is the mode's and the rules'.
- While Ryuzi has no sandbox, a setting that asks for one never passes in silence: the run warns, or it ends (R46).

## Testing decisions

- The seams are AS1 (print runs with the mock Provider, observed through the result texts, the request bodies and the files left on disk) and AS2 on conhost at 120x40 and 80x24 for the prompts, the dialogs and the mode cycle (ADR 0001).
- Effects on the workspace are observed at AS4: the files and processes after approval, denial, a changed argument and cancellation.
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 32 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 32.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | The task tools of the root spec's tool rule are the tools whose name holds `Task` (TaskCreate, TaskGet, TaskList, TaskUpdate, TaskStop, GetTask, McpTaskCheck, McpTaskResumePolling, McpTaskShowQuestion), and they are F12's; TodoWrite is not a task tool and is F08's (R21) | names with `Task`; every tool of background or delegated work | names with `Task` | agent's call |
| D2 | The tools of background tasks, scheduling and worktrees (ScheduleWakeup, CronCreate, CronDelete, CronList, Monitor, Yield, Poll, EnterWorktree, ExitWorktree), of teams and workflows (ListAgents, SendMessage, SendFile, SubagentHandback, Workflow) are F12's, and the tool-server resource and refresh tools (ListMcpResourcesTool, ReadMcpResourceTool, ReadMcpResourceDirTool, RefreshMcpTools, WaitForMcpServers, ReadWidgetContext) are F11's, because those columns name their subject specifically; F08 keeps their permission prompts | the family whose column names the subject; F08 by the root spec's tool rule | the family whose column names the subject | orchestrator's ruling of 2026-12-18 |
| D3 | `--allowedTools`, `--disallowedTools`, `--add-dir`, `/permissions` and `edit-permission-rules` are F09's (permission rules and added directories); the modes and prompts that apply them are F08's | F09; F08 | F09 | agent's call |
| D4 | Every keybinding action is F02's, the permission, confirm and diff contexts included | F02; F08 for the permission and diff contexts | F02 | agent's call |
| D5 | `/rewind`, its aliases and `--rewind-files` are F06's; the snapshot of a file before an edit (R45) is F08's | F06 for the restore; F08 for all checkpoints | F06 for the restore | agent's call |
| D6 | The tools of the vendor's hosted services (memory stores, design, projects, artifacts, cloud sessions, triggers, inbox, self-hosted runners, connector and plugin registries, onboarding, browser setup, feedback), PushNotification and propose_skills, which the reference turns on only in a remotely owned Session or a vendor-hosted environment, are F14's | F14; F08 as deferred rows | F14 | orchestrator's ruling of 2026-12-18 |
| D7 | Auto mode and its subcommands, settings, variables and the GitStatusCheck tool are deferred to the server and web-app phase, as its first item (product-parity/D21) | deferred; not-copied | deferred | agent's call |
| D8 | The tool memory limit (R9) is deferred to the further platforms phase, because a control group exists on Linux only (product-parity/D16) | deferred; in | deferred | agent's call |
| D9 | `edit-sandbox-settings` (R49) serves an editor extension and is deferred to Ryuzi's own editor extension (product-parity/D17); the sandbox itself (R46 to R48) was `in` until D20 | deferred; in | deferred | agent's call |
| D10 | The F08 env-var items are the names of the two env-var searches that name a shell, Bash, PowerShell, a built-in tool, a permission mode, plan mode, checkpoints or the sandbox, read one by one; the other names are left to the families of their subjects | this filter; every name | this filter | agent's call |
| D11 | The row of a tool cites the deviation of the ADR that changes it: WebFetch ADR 0042, WebSearch ADR 0057, ToolSearch ADR 0058, plan mode ADR 0041, the modes ADR 0025 | mark them; leave `in` | mark them | agent's call |
| D12 | `dialogExpiry` and the parked-permission variable (R43) serve a remote client and are deferred (product-parity/D5) | deferred; in | deferred | agent's call |
| D13 | EndConversation, WrapUp, SetGoal, GetGoal and PauseGoal are withdrawn as not applicable (R55): each is enabled only by a vendor feature flag that defaults off, and the build reads no local override of those flags | withdrawn; in | withdrawn | agent's call |
| D14 | A gated tool stays `in` when a user or script can turn it on locally: PowerShell (`CLAUDE_CODE_USE_POWERSHELL_TOOL`), LSP (a connected language server), TodoWrite (`CLAUDE_CODE_ENABLE_TASKS`, `CLAUDE_CODE_ENABLE_TODO_TOOLS`), SendUserMessage (`--brief`, `CLAUDE_CODE_PEWTER_OWL_TOOL`), SendUserFile (`CLAUDE_CODE_ATTACHMENTS_BY_PATH`) and REPL (`CLAUDE_CODE_EXPERIMENTAL_CODE_MODE`) | in; withdrawn | in | agent's call |
| D15 | The WebSearch row (R19) and the web prompt row (R37) also cite the deviation of ADR 0053. Only explicit permission releases a query: a shared project allow, workspace trust, a fetch permission or bypass mode alone does not, and print mode needs an explicit WebSearch grant. ADR 0057 replaced the search service of ADR 0053, and its consent rules stand | mark them; leave R19 at ADR 0057 and R37 `in` | mark them | agent's call |
| D16 | The rows R1, R2, R7, R8, R12, R20, R26, R28, R29, R35, R38, R42 and R44 say what 2.1.358 does where its changelog changes them (product-parity/D50). R57 and R58 are new capabilities of later versions. Each sentence cites its entry, and the ledger names the ticket that builds the change | change the rows; keep the rows of 2.1.337 | change the rows | agent's call |
| D17 | R59 and R60 are capabilities of 2.1.337 that the survey missed: the files whose change asks in every mode, and the start file of the user's shell. The setting `permissions.denyInsteadOfPrompting` joins the sentence of R29, which lists its surface item | add the rows; a gap of R29, R36 and R5 | add the rows | agent's call |
| D18 | The two plan agent counts leave R28, because the Model decides since 2.1.345 and neither name is in the strings of 2.1.358. Ticket 14 confirms it with a run, and the surface list keeps both names for 2.1.337 | leave R28; keep them | leave R28 | agent's call |
| D19 | The tools that only the types of 2.1.358 have are no requirement of F08, because the terminal program does not offer them by itself: SwitchModel and MarkChapter need a desktop or remote host, NoReplyNeeded, ThreadsReadMessages and ThreadsSendMessage a team's chat thread, CodeHost the hosted review, SavePlugin an account of the vendor, and `wait` is offered by no text or changelog entry that names a switch. OtherAgentsCheck belongs to auto mode (R32). McpEvents and read_app_message are F11's to judge | no requirement; a row for each | no requirement | agent's call |
| D20 | Real confinement of commands waits until after the first release (product-parity/D52). R46 keeps what a user meets while no sandbox can confine a command, R61 is its other half, and R61, R47, R48 and R57 are `deferred: after the first release`. Ticket 25 holds them, and 19, 20 and 39 are cancelled | the "not available" behaviour now and the rest later; confinement now; not copied | the "not available" behaviour now and the rest later | owner ruling, 2027-01-01 |
| D21 | REPL mode (R53) is built only when a probe of 2.1.358 shows it, with the refusals that protect the user and without those that name the vendor, for every Provider and Model ([ADR 0107](../../adr/0107-turn-on-repl-mode-without-the-refusals-that-name-the-vendor.md)). D14 keeps the row `in` | keep the refusals that do not name the vendor; keep all; keep none; defer | keep the refusals that do not name the vendor | owner ruling, 2027-01-01 |
| D22 | While Ryuzi has no sandbox, it says so in its own words where the reference's would be untrue for Ryuzi: the reason (the recorded one names a switch of the vendor), the answer of `/sandbox` (the recorded one names platforms on which Ryuzi has no sandbox either), and the sentence of `sandbox uninstall` about a Windows account that Ryuzi never creates. The rest is the reference's, word for word. R46 cites ADR 0022 for it, whose rule covers the first and whose not-available line the second takes over | its own words in these three places; the recorded words everywhere | its own words in these three places | agent's call |
| D23 | `CLAUDE_CODE_SANDBOXED` and `IS_SANDBOX` get a row of their own (R62). They tell the program that somebody else's sandbox surrounds it, so they act today and do not wait for R61. The other sandbox variables act only on a command that runs confined and go to R61 | a row of their own; deferred with R61 | a row of their own | agent's call |
| D24 | R7, R8, R10 and R14 hold for every Provider and Model where the changelog names only some (the reason of a flagged removal, fewer needless questions, the early start of PowerShell, 500 files at once) ([ADR 0106](../../adr/0106-offer-a-feature-for-every-provider-where-the-reference-leaves-some-out.md)) | every Provider; as the changelog limits them | every Provider | agent's call |
| D25 | `AI_AGENT` has the reference's form with Ryuzi's name: `ryuzi_<version>_harness` for every program that Ryuzi starts and `ryuzi_<version>_agent` for a command of the Model ([ADR 0050](../../adr/0050-speak-mcp-over-http-under-ryuzis-identity-and-protect-its-sign-in-state.md), amended) | Ryuzi's name in the reference's form; do not set it | Ryuzi's name in the reference's form | owner ruling, 2027-01-01 |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 32).

## Out of scope

- The permission rules, their sources, their lint warnings and the added directories: F09.
- The Agent tool, sub-agent types, the task tools and background Tasks: F12.
- The Skill tool: F10. A tool server's own tools and the tool-server resource and refresh tools: F11.
- The tools of background tasks, scheduling, worktrees, teams and workflows: F12. The tools of the vendor's hosted services: F14.
- `/rewind` and the restore of files and conversation: F06.

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md)
- ADRs: [0025](../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md), [0041](../../adr/0041-ask-and-approve-plans-without-the-hosted-check-or-auto-mode.md), [0042](../../adr/0042-fetch-without-the-hosted-domain-check.md), [0053](../../adr/0053-require-explicit-permission-for-anthropic-web-search.md), [0057](../../adr/0057-send-web-search-to-a-named-search-service-for-every-model.md), [0058](../../adr/0058-load-deferred-tools-through-tool-search-in-a-form-every-provider-accepts.md), [0076](../../adr/0076-wait-for-ryuzis-own-hosts-for-capabilities-that-need-a-host-or-the-vendors-services.md), [0106](../../adr/0106-offer-a-feature-for-every-provider-where-the-reference-leaves-some-out.md), [0107](../../adr/0107-turn-on-repl-mode-without-the-refusals-that-name-the-vendor.md)
