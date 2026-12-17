---
title: "F08 Actions and tools: the built-in tools and their inputs, permission prompts and modes, diffs and checkpoints, and the sandbox"
spec_id: f08-actions-and-tools
status: draft
size: standard
created: 2026-12-18
approved: ""
approved_digest: ""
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
| **R1** | The Bash tool runs `command` with its `description`, `timeout` and `run_in_background` inputs and returns the recorded result texts: stdout, then stderr, and `Exit code <n>` for a nonzero exit. | chunk-apeq4vjx.js: "searchHint:"execute shell commands""; research/register.md, the Bash failures rows | in |
| **R2** | A Bash `timeout` defaults to 120000 ms, is capped at the maximum that `BASH_DEFAULT_TIMEOUT_MS` and `BASH_MAX_TIMEOUT_MS` set, and a command that reaches it is ended with exit code 143 and "Command timed out after <n>s", or moved to the background where the reference moves it. | chunk-apeq4vjx.js: "Command did not complete within its ${le}s timeout and was m"; research/register.md, the Bash process control rows | in |
| **R3** | A successful command's output over the limit (30000 characters, or what `BASH_MAX_OUTPUT_LENGTH` or `bashOutputMaxChars` sets) is saved to the profile and replaced by a preview that names the file. | chunk-w5hzhzjk.js: "How many characters of a successful Bash or PowerShell command's output Claude receives inline" | in |
| **R4** | `run_in_background` and ctrl+b move a running command to the background at once, with `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` as its limit there. | chunk-gw03y702.js: "BASH_DEFAULT_BACKGROUND_TIMEOUT_MS:()=>lN"; research/register.md, the Bash process control rows | in |
| **R5** | The shell the Bash tool starts follows `CLAUDE_CODE_SHELL`, `CLAUDE_CODE_SHELL_PREFIX`, `CLAUDE_CODE_GIT_BASH_PATH`, `CLAUDE_ENV_FILE`, the working-directory and launcher variables, and `disableWindowsBashCommandSplit`. | chunk-gw03y702.js: "CLAUDE_CODE_SHELL:()=>ZU,CLAUDE_CODE_SHELL_PREFIX:()=>JU" | in |
| **R6** | With `bashEditDiffEnabled` or `CLAUDE_CODE_BASH_EDIT_DIFF`, the Bash tool shows a diff of the files a command changed. | chunk-w5hzhzjk.js: "Whether the Bash tool shows a diff of the files a Bash command changed" | in |
| **R7** | Removal and move commands aimed at the workspace, its parent or its siblings are decided as recorded in the default mode, with the removal-prompt variables applied. | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_DANGEROUS_RM_TIMEOUT:()=>Te"; research/register.md, the workspace removal commands row | in |
| **R8** | A Bash command is allowed, asked about or denied by its shape: read-only commands, operators, redirections and paths outside the working directories decide as recorded. | chunk-apeq4vjx.js: "searchHint:"execute shell commands""; research/register.md, the Bash in the default mode rows | in |
| **R9** | `CLAUDE_CODE_TOOL_MEMORY_LIMIT` and `CLAUDE_CODE_TOOL_MEMORY_CGROUP_EXCLUDE` limit the memory of a tool's process through a control group (product-parity/D16). | chunk-gw03y702.js: "CLAUDE_CODE_TOOL_MEMORY_LIMIT:()=>LN" | deferred: further platforms phase |
| **R10** | With `CLAUDE_CODE_USE_POWERSHELL_TOOL`, the PowerShell tool runs a PowerShell command with Bash's inputs, asks with its "PowerShell command" prompt, and follows the PowerShell variables. | chunk-38kgbnz8.js: "searchHint:"execute Windows PowerShell commands"" | in |
| **R11** | The Read tool reads a file, an image, a PDF (by `pages`) or a notebook from `file_path` at `offset` and `limit`, with `allow_large` and the read limit variables. | chunk-apeq4vjx.js: "searchHint:"read files, images, PDFs, notebooks""; research/register.md, the Read rows | in |
| **R12** | The Edit tool replaces `old_string` with `new_string` (all of them with `replace_all`), checks its input before the permission check, and refuses a stale or unread file as recorded. | chunk-apeq4vjx.js: "searchHint:"modify file contents in place""; research/register.md, the Edit failures rows | in |
| **R13** | The Write tool creates or overwrites `file_path` with `content`, with the read-first rule for an existing file. | chunk-apeq4vjx.js: "searchHint:"create or overwrite files""; research/register.md, the Write rows | in |
| **R14** | The Glob tool lists the files that match `pattern` under `path`, following the Glob variables for hidden files, ignore files and its timeout. | chunk-apeq4vjx.js: "searchHint:"find files by name pattern or wildcard"" | in |
| **R15** | The Grep tool searches file contents with its 15 inputs and returns the recorded output modes, following the ripgrep and native-search variables. | chunk-apeq4vjx.js: "searchHint:"search file contents with regex (ripgrep)"" | in |
| **R16** | The NotebookEdit tool replaces, inserts or deletes a notebook cell, and leaves the other cells and the metadata unchanged. | chunk-gdz2eg6a.js: "searchHint:"edit Jupyter notebook cells (.ipynb)""; research/register.md, the NotebookEdit rows | in |
| **R17** | With `ENABLE_LSP_TOOL` and a language server, the LSP tool answers definition, reference, symbol and hover operations. | chunk-706v46py.js: "searchHint:"code intelligence (definitions, references, symbols, hover)"" | in |
| **R18** | The WebFetch tool fetches `url`, answers `prompt` about the page from `offset`, follows the recorded redirect, size and cache limits and the WebFetch variables, and checks the domain before the request. | chunk-apeq4vjx.js: "searchHint:"fetch and extract content from a URL""; research/register.md, the WebFetch rows | in; Deviates: ADR 0042 |
| **R19** | The WebSearch tool searches the web for `query` within `allowed_domains` and `blocked_domains` and returns its sources, following the web search variables. | chunk-706v46py.js: "searchHint:"search the web for current information""; research/register.md, the WebSearch rows | in; Deviates: ADR 0057 |
| **R20** | The AskUserQuestion tool shows one to four questions with options, previews and an Other input, returns the answers with the call's id, and follows `askUserQuestionTimeout` and the question variables. | chunk-8a0csnnw.js: "searchHint:"prompt the user with a multiple-choice question""; research/register.md, the AskUserQuestion rows | in |
| **R21** | The TodoWrite tool replaces the Session's checklist of `todos` and shows it, offered where `CLAUDE_CODE_ENABLE_TODO_TOOLS` and `todoFeatureEnabled` allow. | chunk-706v46py.js: "searchHint:"manage the session task checklist"" | in |
| **R22** | Deferred tools are offered by name and loaded through the ToolSearch tool (`select:` lookups and keyword searches, `max_results`), following the tool search variables. | chunk-mhtjeqr1.js: "Reserved placeholder that keeps deferred tool loading active; never call this tool." | in; Deviates: ADR 0058 |
| **R23** | `--tools` sets which built-in tools a Session offers. | chunk-ht86dyvc.js: ".option("--tools <tools...>"" | in |
| **R24** | Tool calls of one reply run at the same time where the tool is read-only for that input, up to `CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY`. | chunk-gw03y702.js: "CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY:()=>PM" | in |
| **R25** | A tool call's input is conformed to the tool's schema (members in schema order, defaults added) before its decision and its records. | chunk-apeq4vjx.js: "searchHint:"execute shell commands""; research/register.md, the tool vocabulary paragraph | in |
| **R26** | Plan mode: the EnterPlanMode and ExitPlanMode tools, `/plan`, the "Ready to code?" dialog with its choices, and `showClearContextOnPlanAccept`. | chunk-7efwbsvy.js: "title:"Ready to code?",subtitle:is?void 0:"Her"; research/register.md, the plan dialog rows | in; Deviates: ADR 0041 |
| **R27** | Plan files are named and placed as recorded, under `plansDirectory` when it is set, and ctrl+g opens the plan in the external editor. | chunk-w5hzhzjk.js: "Custom directory for plan files, relative to project root."; research/register.md, the ctrl+g and plan file names row | in |
| **R28** | `--plan-mode-instructions`, `--plan-mode-required` and the plan variables change plan mode's instructions, require it before implementation, and set its agent counts. | chunk-ht86dyvc.js: "new wi("--plan-mode-required","Require plan mode before implementation")" | in |
| **R29** | `--permission-mode` and the settings choose one of `default`, `acceptEdits`, `plan`, `dontAsk` and `bypassPermissions`, and each mode allows, asks or denies a call as recorded. | chunk-ht86dyvc.js: "new wi("--permission-mode <mode>","Permission mode to use for the session")"; research/register.md, the dontAsk and bypassPermissions rows | in; Deviates: ADR 0025 |
| **R30** | `--dangerously-skip-permissions` and `--allow-dangerously-skip-permissions` start or offer bypassPermissions after its dialog, which `skipDangerousModePermissionPrompt` records as accepted. | chunk-ht86dyvc.js: ".option("--dangerously-skip-permissions"" | in |
| **R31** | Shift+Tab cycles the permission modes in the composer, and the footer names the active mode with the recorded notices. | chunk-z0vtgbmd.js: ""chat:cycleMode""; research/register.md, the mode cycle rows | in |
| **R32** | Auto mode: `--enable-auto-mode`, the `auto-mode` subcommands, `/auto-mode-setup`, `disableAutoMode`, the GitStatusCheck tool and the auto mode variables (product-parity/D21). | chunk-sk23fbq3.js: "s.command("auto-mode").description("Inspect or reset auto mode configuration")" | deferred: after the daily core |
| **R33** | `--inherit-permission-mode` carries a parent Session's mode into a Session where nothing else sets one. | chunk-ht86dyvc.js: "Permission mode carried from a parent session, used only when nothing else configures one" | in |
| **R34** | In print mode, `--permission-prompt-tool` names a tool that answers permission prompts, and `--permission-prompts none` denies anything that would prompt. | chunk-ht86dyvc.js: "MCP tool to use for permission prompts (only works with --print)" | in |
| **R35** | The Bash prompt shows the command and its description, offers the recorded choices with digits, Tab to amend and a rule that can be edited, and runs, refuses or saves as chosen. | chunk-7efwbsvy.js: "children:"Do you want to proceed?"}"; research/register.md, the Bash prompt rows | in |
| **R36** | The file prompts (Create file, Overwrite file and Edit file with a diff preview, Read outside the working directories, Edit notebook) show their target and choices and act as recorded. | chunk-9mrg4cy5.js: "D="Overwrite file",b="overwrite""; research/register.md, the Edit and Write prompt rows | in |
| **R37** | The WebFetch and WebSearch prompts name the host or query, offer the recorded choices, and send nothing before approval. | chunk-apeq4vjx.js: "searchHint:"fetch and extract content from a URL""; research/register.md, the WebFetch and WebSearch choices row | in |
| **R38** | Several pending calls are answered one prompt at a time: No and Escape refuse each, keys typed before a prompt is drawn are held, and a command queued behind a prompt waits, as recorded. | chunk-7efwbsvy.js: "children:"Do you want to proceed?"}"; research/register.md, the pending Write rows | in |
| **R39** | A prompt's folder choice grants the folder for the Session, announces it in the next request, and names the deepest existing folder of a target outside. | chunk-apeq4vjx.js: "searchHint:"read files, images, PDFs, notebooks""; research/register.md, the grants rows | in |
| **R40** | A refused call returns the recorded error result to the Model, in print mode where nobody can be asked included, and the journal records the refusal. | chunk-apeq4vjx.js: "searchHint:"execute shell commands""; research/register.md, the Bash with no hook or permission rule row | in |
| **R41** | A sub-agent's calls are decided by the launching Session's mode and prompts, as recorded for delegated Bash and Write. | chunk-g998fret.js: "searchHint:"delegate work to a subagent""; research/register.md, the sub-agent permission rows | in |
| **R42** | While a prompt waits, the screen shows "Waiting for permission…", the Model is told when the user has not heard from it in a while, and `CLAUDE_CODE_USER_DIALOG_TIMEOUT_MS` ends a dialog. | chunk-7efwbsvy.js: ""Waiting for permission\u2026""; chunk-apeq4vjx.js: "The user hasn't heard from you in a while." | in |
| **R43** | A permission dialog forwarded to a remote client is parked for `dialogExpiry` or `CLAUDE_CODE_PARKED_PERMISSION_WAIT_MS` (product-parity/D5). | chunk-w5hzhzjk.js: "dialogExpiry:()=>B(["60s","5m","10m","never"])" | deferred: server and web-app phase |
| **R44** | `/diff` shows the uncommitted changes and the diff of each Turn, inline or in a panel. | chunk-apeq4vjx.js: "View uncommitted changes and per-turn diff" | in |
| **R45** | Files are snapshotted before an edit so that a rewind can restore them, unless `fileCheckpointingEnabled` or the checkpoint variables turn it off. | chunk-w5hzhzjk.js: "Snapshot files before edits so /rewind can restore them." | in |
| **R46** | With the `sandbox` settings, Bash and PowerShell commands run sandboxed, `dangerouslyDisableSandbox` asks to run one outside, and the sandbox variables apply. | chunk-apeq4vjx.js: "dangerouslyDisableSandbox:M().optional().describe("Flag to i" | in |
| **R47** | `/sandbox` shows the sandbox posture and changes it. | chunk-apeq4vjx.js: "name:"sandbox",get description(){let e=Oe.isSandboxingEnabled()" | in |
| **R48** | The `sandbox` subcommands install, report and remove the Windows sandbox user and network filters. | chunk-sk23fbq3.js: "Install the Windows sandbox user and network filters." | in |
| **R49** | `edit-sandbox-settings` applies one sandbox settings edit for an editor extension (product-parity/D17). | chunk-gj0z18zb.js: "Apply one sandbox settings edit read as JSON from stdin" | deferred: server and web-app phase |
| **R50** | The StructuredOutput tool returns the final reply as the structured output that `--json-schema` asks for (f01/R22). | chunk-wvbg23tp.js: "searchHint:"return the final response as structured JSON"" | in |
| **R51** | The ReportFindings tool returns code-review findings as a structured list. | chunk-706v46py.js: "searchHint:"report code-review findings as a structured list"" | in |
| **R52** | The ScheduleWakeup tool schedules the Session's next Turn after `delaySeconds`, or stops the schedule. | chunk-p9y6rpay.js: ""ScheduleWakeup","SendFeedback","SendMes" | in |
| **R53** | The CronCreate, CronDelete and CronList tools schedule, cancel and list recurring or one-shot prompts, unless `CLAUDE_CODE_DISABLE_CRON` is set. | chunk-rz4hgjf2.js: "searchHint:"schedule a recurring or one-shot prompt"" | in |
| **R54** | The Monitor tool watches a command or a WebSocket and turns each output line into a notification, after its "Monitor command" prompt. | chunk-pttehbb1.js: "searchHint:"watch, monitor, or keep an eye on a process/log/command" | in |
| **R55** | The EnterWorktree and ExitWorktree tools move the Session into a worktree and back, keeping or removing it. | chunk-706v46py.js: "searchHint:"exit a worktree session and return to the original directory"" | in |
| **R56** | The Workflow tool runs a workflow script that orchestrates sub-agents. | chunk-8d7sd4x9.js: "searchHint:"orchestrate subagents with deterministic JavaScript workflow"" | in |
| **R57** | The ListAgents, SendMessage and SendFile tools list the agents and Sessions that can be reached and send them messages or files. | chunk-k56wtb0k.js: "searchHint:"list agents you can SendMessage to"" | in |
| **R58** | The SubagentHandback, Yield and Poll tools deliver a sub-agent's final report, wait for background work, and receive queued harness events. | chunk-dy1shxyf.js: "searchHint:"deliver your final report to the agent that spawned you"" | in |
| **R59** | The SendUserMessage, SendUserFile and PushNotification tools send the user a message, files or a terminal notification. | chunk-wa3pvff1.js: "searchHint:"send a notification to the user via terminal and optionally mobile"" | in |
| **R60** | The EndConversation tool ends the conversation when the user asks or after sustained abuse. | chunk-1pyk47mw.js: "searchHint:"end the conversation \u2014" | in |
| **R61** | The WrapUp tool offers the user a next step with reply buttons when a Turn ends. | chunk-706v46py.js: "searchHint:"offer the user a next step when a turn ends"" | in |
| **R62** | With `CLAUDE_CODE_REPL`, the REPL tool runs JavaScript with programmatic access to the other tools. | chunk-ar95wx5w.js: "searchHint:"execute JavaScript with programmatic tool access"" | in |
| **R63** | The SetGoal, GetGoal and PauseGoal tools set, read and pause the Session's goal condition, with `CLAUDE_CODE_GOAL_CHECKIN_MINUTES`. | chunk-40n1g5xq.js: "searchHint:"set a session goal condition, asking the user first (set_goal)"" | in |
| **R64** | The tool-server resource tools (ListMcpResourcesTool, ReadMcpResourceTool, ReadMcpResourceDirTool), RefreshMcpTools, ReadWidgetContext and WaitForMcpServers read and refresh what connected tool servers offer. | chunk-rk6sjbvx.js: "searchHint:"list resources from connected MCP servers"" | in |
| **R65** | The propose_skills tool proposes skills from recurring procedures for the user to review and save. | chunk-5gpk7yzd.js: "searchHint:"propose skills from recurring procedures for the user to review and save"" | in |
| **R66** | The memory store tools (memory_list, memory_read, memory_write) read and write the vendor's hosted memory stores (product-parity/D5, product-parity/D19). | chunk-3xbbwbcr.js: "searchHint:"save a document to a memory store"" | deferred: server and web-app phase |
| **R67** | The design, project and artifact tools (ClaudeDesign, DesignSync, Projects, SendToProject, SendToProjectContext, Artifact, ArtifactComments, ArtifactData, ArtifactCheck, AppifactRepl) and the `CLAUDE_CODE_ARTIFACT_*` variables work with the vendor's hosted projects and pages (product-parity/D19). | chunk-yx0ap946.js: "searchHint:"render an HTML file to a claude.ai web page"" | deferred: server and web-app phase |
| **R68** | The cloud session, trigger, notification and inbox tools (ReadCloudSession, RemoteTrigger, ReadNotifications, FetchInboxMessage) read and drive remotely owned work (product-parity/D5, product-parity/D17). | chunk-706v46py.js: "searchHint:"read a cloud session's report, transcript and status"" | deferred: server and web-app phase |
| **R69** | The self-hosted runner tools read, start and requeue the runners of a self-hosted environment (product-parity/D5). | chunk-gv6z86c7.js: "searchHint:"list registered self-hosted runners for an environment"" | deferred: server and web-app phase |
| **R70** | The connector, plugin and skill suggestion tools (ListConnectors, SearchMcpRegistry, SuggestConnectors, SuggestPluginInstall, SuggestSkills, PublishPlugin) use the vendor's hosted registries and libraries (product-parity/D19). | chunk-yy4gj6ra.js: "searchHint:"discover MCP connectors by keyword"" | deferred: server and web-app phase |
| **R71** | The onboarding, browser setup and feedback tools (ShareOnboardingGuide, ShowOnboardingRolePicker, OfferChromeSetup, SendFeedback) use the vendor's hosted sharing, browser and feedback services (product-parity/D19). | chunk-706v46py.js: "searchHint:"offer the user Claude in Chrome setup for their own browser"" | deferred: server and web-app phase |

Acceptance examples:

- R1: Given `--allowedTools Bash` and a queued call whose command exits nonzero, when the print run ends, then the tool result is an error whose text starts with `Exit code <n>` followed by stdout and stderr, as `fixtures/authorization/bash-failures-print.json` records.
- R2: Given `BASH_MAX_TIMEOUT_MS=2000` and a call with `timeout` 5000, when it runs, then the timeout used is 2000 ms, as `fixtures/authorization/bash-process-control-print.json` records.
- R12: Given an Edit whose `old_string` is missing from the file, when the print run decides it, then the input error is returned before any permission check and the file is unchanged.
- R29: Given `--permission-mode dontAsk` and a Bash `mkdir`, when the call arrives, then it is denied without a prompt with the recorded text, as `fixtures/authorization/dont-ask-and-bypass-print.json` records.
- R35: Given `--permission-mode default` and a Bash call, when the prompt is drawn and the user presses 4, then the call is refused and the command does not run.
- R40: Given no hook and no rule in a default-mode print run, when three Bash calls arrive, then each result has `is_error` true, `log.txt` and `sub` are not created, and the refusals are in `permission_denials`, as `fixtures/authorization/bash-no-hook-baseline-print.json` records.

Notes on the rows:

- R1 to R25 own the tools and their input keys. The records a tool's progress or result produces are F01's (f01/R40 for `tool_progress`, f01/R33 for the permission records).
- R29 to R34 own the modes; the permission rules that a mode applies, their sources and the added directories are F09's.
- R41 owns the decision of a sub-agent's call; launching the sub-agent and the Agent tool are F12's.
- R45 owns the snapshot of a file before an edit; `/rewind` and the restore are F06's.
- R50 to R65 are tools by the root spec's tool rule (a tool belongs to F08 unless it is the Agent tool, a task tool, the Skill tool or a tool server's tool). The behaviour they serve may be another family's subject: scheduling and worktrees (R52 to R55), workflows and teams (R56 to R58) are F12's, and the tool servers behind R64 are F11's. Those families cite these rows for the tool and own the behaviour behind it.

## Current state

The survey of 2026-12-17 traced 60 capabilities for F08 (notes in the run's research folder of the main checkout, `ref-f08.md` and its detail file). For F08:

- Ryuzi offers Bash, Read, Edit, Write, Glob, Grep, NotebookEdit, WebFetch, WebSearch, AskUserQuestion, EnterPlanMode, ExitPlanMode and ToolSearch, with the reference's input keys, except Bash's `dangerouslyDisableSandbox` and Read's `pages` (`src/application/tools.rs`).
- The modes `default`, `acceptEdits`, `plan`, `dontAsk` and `bypassPermissions` are built, without auto mode (ADR 0025, ADR 0041). The Bash, file, notebook and web prompts are built and compared at 120x40 (`tests/terminal_shell.rs`, `tests/terminal_plan.rs`).
- Ryuzi has no PowerShell, LSP, TodoWrite, Monitor, Cron, worktree, Workflow or messaging tool, no `/diff`, no sandbox, and reads none of the output-limit, checkpoint or tool search variables.
- The verbatim register part of this family is [research/register.md](research/register.md).

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is `D:\Documents\repo\reference\claude-code-2.1.337\`. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- Bash's recorded limits: a default timeout of 120000 ms, a maximum of 600000 ms, and 30000 characters of output inline (`fixtures/authorization/bash-process-control-print.json`).

## Approaches considered

1. **One row per tool or per prompt, with the hosted tools grouped by the service they need (chosen).** Each core tool can be delivered and ticketed alone, and the 30 hosted tools share six deferred rows. The surface list still names every tool and input key.
2. One row per input key. Rejected: 141 rows that differ only in a name, and tickets that cut one tool many ways.
3. Leaving the tools whose behaviour is another family's subject (the worktree, schedule, workflow and messaging tools) to those families. Rejected for the surface list: the root spec's tool rule gives every tool to F08 except the Agent tool, the task tools, the Skill tool and the tools of a tool server. The rows here own the tool; the behaviour stays with its family (Notes on the rows).

## Design

### Ownership in this family

- The tools are every tool the `tool` search returns, plus the tools the reference's public tool list names without a `searchHint` (ToolSearch, ScheduleWakeup, EnterWorktree, WaitForMcpServers) and the DeferredToolPlaceholder, except: the Agent tool, the task tools and the Skill tool. The task tools are the tools whose name holds `Task` (TaskCreate, TaskGet, TaskList, TaskUpdate, TaskStop, GetTask and the three McpTask tools); they are F12's (D1).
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
- A tool whose recorded schema is the only measurement (ReportFindings, ScheduleWakeup, Workflow) is `measured` for its offer and `unmeasured` for its behaviour, and the gap says so.
- Text that a tool returns, a page WebFetch reads or a file Read returns cannot grant a permission; the decision is the mode's and the rules'.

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
| D2 | Every other tool is F08's, the worktree, schedule, workflow, messaging and hosted tools included, because the root spec's tool rule names only the Agent tool, the task tools, the Skill tool and a tool server's tools as exceptions; their behaviour is cited from the family of its subject | F08 by the tool rule; the family of each tool's subject | F08 by the tool rule | agent's call |
| D3 | `--allowedTools`, `--disallowedTools`, `--add-dir`, `/permissions` and `edit-permission-rules` are F09's (permission rules and added directories); the modes and prompts that apply them are F08's | F09; F08 | F09 | agent's call |
| D4 | Every keybinding action is F02's, the permission, confirm and diff contexts included | F02; F08 for the permission and diff contexts | F02 | agent's call |
| D5 | `/rewind`, its aliases and `--rewind-files` are F06's; the snapshot of a file before an edit (R45) is F08's | F06 for the restore; F08 for all checkpoints | F06 for the restore | agent's call |
| D6 | The hosted tools share six rows by the service they need (R66 to R71), deferred to the server and web-app phase under product-parity/D5, D17 and D19 | deferred; not-copied as vendor-hosted | deferred | agent's call |
| D7 | Auto mode and its subcommands, settings, variables and the GitStatusCheck tool are deferred until after the daily core (product-parity/D21) | deferred; not-copied | deferred | agent's call |
| D8 | The tool memory limit (R9) is deferred to the further platforms phase, because a control group exists on Linux only (product-parity/D16) | deferred; in | deferred | agent's call |
| D9 | `edit-sandbox-settings` (R49) serves an editor extension and is deferred to Ryuzi's own editor extension (product-parity/D17); the sandbox itself (R46 to R48) is `in` | deferred; in | deferred | agent's call |
| D10 | The F08 env-var items are the names of the two env-var searches that name a shell, Bash, PowerShell, a built-in tool, a permission mode, plan mode, checkpoints or the sandbox, read one by one; the other names are left to the families of their subjects | this filter; every name | this filter | agent's call |
| D11 | The row of a tool cites the deviation of the ADR that changes it: WebFetch ADR 0042, WebSearch ADR 0057, ToolSearch ADR 0058, plan mode ADR 0041, the modes ADR 0025 | mark them; leave `in` | mark them | agent's call |
| D12 | `dialogExpiry` and the parked-permission variable (R43) serve a remote client and are deferred (product-parity/D5) | deferred; in | deferred | agent's call |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 32).

## Out of scope

- The permission rules, their sources, their lint warnings and the added directories: F09.
- The Agent tool, sub-agent types, the task tools and background Tasks: F12.
- The Skill tool: F10. A tool server's own tools: F11.
- `/rewind` and the restore of files and conversation: F06.

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md)
- ADRs: [0025](../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md), [0041](../../adr/0041-ask-and-approve-plans-without-the-hosted-check-or-auto-mode.md), [0042](../../adr/0042-fetch-without-the-hosted-domain-check.md), [0053](../../adr/0053-require-explicit-permission-for-anthropic-web-search.md), [0057](../../adr/0057-send-web-search-to-a-named-search-service-for-every-model.md), [0058](../../adr/0058-load-deferred-tools-through-tool-search-in-a-form-every-provider-accepts.md)
