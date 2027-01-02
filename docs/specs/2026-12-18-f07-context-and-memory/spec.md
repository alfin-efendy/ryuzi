---
title: "F07 Context and memory: instruction files, the system prompt, environment information, attachments, prompt caching, compaction and memory"
spec_id: f07-context-and-memory
status: in-progress
size: standard
created: 2026-12-18
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:5ae8dccefc3937c88cb9cc8b6b01576bba2866f095ffac230056fa7ea7a48d46"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F07 Context and memory: instruction files, the system prompt, environment information, attachments, prompt caching, compaction and memory

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F07: the instruction files and their imports, the system prompt and its options, the environment information and the reminders sent with a prompt, the files a mention attaches as context, the prompt cache markers and their switches, compaction, and memory. Each capability is one requirement row with its reference evidence and its scope. The state of each row and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As a developer, I can inspect and control the context of a request." Its distinguishing observation: "Compare the request received for two different workspaces: only eligible instructions, sources, attachments and memory are present. Compaction affects future context, not the source files or consent."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic".

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids and paths of the verbatim register part.

## Goals, non-goals, anti-goals

- Goal: every F07 item that the extraction method of the root spec returns is owned by one row here.
- Goal: a developer can tell from the ledger which parts of a request's context Ryuzi assembles as the reference does today.
- Non-goal: closing a gap or measuring the reference again. Rows without a measurement stay `unmeasured`.
- Non-goal: the tools that read files (`Read`, `Grep`, `Glob`, `ToolSearch` and the memory store tools). They are F08's, and their results are F08's rows, although the old register lists their fixtures under F07.
- Anti-goal: a context block that Ryuzi invents, or text of the reference's own prompts sent under Ryuzi's name. The places, order and markers of the blocks follow the reference; the prose in them is Ryuzi's own (ADR 0025).

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | The user, ancestor, workspace, alternate and local instruction files load at start in the order user, project (outermost first), local, each with its label, as one instructions reminder at the start of the first user message; the fallback name loads only where no primary file exists, and the user file comes from the profile folder alone, wherever a variable puts that folder. | chunk-apeq4vjx.js: "var nVr=["CLAUDE.md",Pk(".claude","CLAUDE.md"),"CLAUDE.local.md"]"; changelog 2.1.347: "when it's set, `~/.claude` instructions stop loading"; research/register.md, the instruction file names and the ancestor, child, local and user files rows | in; Deviates: ADR 0026 |
| **R2** | The rules files of a project's rules folder load as project sources and those of the profile's rules folder as user sources, a link there that cannot be read hides no other rule, and a rule with `paths` front matter loads only after a read of a matching file, without its front matter. | chunk-apeq4vjx.js: "N4(".claude","AGENTS.md"),N4(".claude","rules")]"; chunk-48dbct1s.js: "function Bgn(){return et(rt(),"rules")}"; changelog 2.1.345: "Fixed rules in `~/.claude/rules` being ignored when that folder has a link"; research/register.md, the imports and rules row | in; Deviates: ADR 0026 |
| **R3** | An `@path` line imports a file to depth 4, also when a comma or a period follows the path; the importing file is sent unchanged and each import follows as its own source; imports in code, in a comment, beyond depth 4, missing or cyclic are dropped without notice. | chunk-apeq4vjx.js: "use \'@path/to/import\' syntax instead"; changelog 2.1.339: "Fixed `CLAUDE.md` imports of Markdown files not loading when a comma or period follows"; research/register.md, the import paths, code and cycles row | in |
| **R4** | At start, a project file that imports files outside the working directory, by their path or through a link, shows the external-imports dialog; the answer is kept in the project's entry, and only an approval loads the outside files. | chunk-hazx8h7g.js: "E="Allow external CLAUDE.md file imports?""; changelog 2.1.354: "Fixed CLAUDE.md imports that go through a link to a file outside the project"; research/register.md, the external-imports dialog rows | in; Deviates: ADR 0023 |
| **R5** | After a `Read`, `Edit` or `Write` in a child folder, that folder's instruction files and matching scoped rules follow the tool result once, and the screen draws a `Loaded` row; `Grep` and `Glob` attach none. | chunk-apeq4vjx.js: "v.push({type:"nested_memory",path:z.path"; research/register.md, the child instruction files after tool calls row | in; Deviates: ADR 0026 |
| **R6** | The instruction-file switch removes every instruction source, user and local included. | chunk-apeq4vjx.js: "async function TFn(e,o,s,g){if(r.CLAUDE_CODE_DISABLE_CLAUDE_MDS)return[]" | in; Deviates: ADR 0026 |
| **R7** | The instruction files of an added directory load as project sources only with the added-directories switch, or for the directories that `--instruction-dirs` names. | chunk-apeq4vjx.js: "function sFn(){return CCl()??Ie(r.CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD)}"; chunk-ht86dyvc.js: "Load instruction files from these added directories, given as a JSON list" | in; Deviates: ADR 0026 |
| **R8** | `claudeMdExcludes` leaves out the user, project and local instruction files that match its globs or absolute paths. | chunk-w5hzhzjk.js: "claudeMdExcludes:()=>P(n()).optional().describe('Glob patterns or absolute paths of CLAUDE.md files" | in |
| **R9** | The managed `claudeMd` setting adds organization-managed instructions, honoured only from managed settings. | chunk-w5hzhzjk.js: "CLAUDE.md-style instructions injected as organization-managed memory." | in |
| **R10** | Instruction files over the per-file or the total character limit, which grow with the Model's window, raise an instruction size warning at start and a line in `/status`. | chunk-apeq4vjx.js: "filesOverLimit:H(e,(_)=>_.content.length>s),totalOverLimit:h.totalChars>g"; chunk-95501bc6.js: "X0={id:"large-memory-files",tier:"warning",type:"warning""; chunk-qpykgg62.js: "Instruction files will impact performance:" | in |
| **R11** | Two workspaces that share a profile each send only their own instruction files and working directory, and in a repository's subfolder the walk continues past the repository root. | chunk-apeq4vjx.js: "async function TFn(e,o,s,g){if(r.CLAUDE_CODE_DISABLE_CLAUDE_MDS)return[]"; research/register.md, the workspace isolation and a repository subfolder row | in; Deviates: ADR 0026 |
| **R12** | The system field has three blocks in a fixed order, a header line, an identity block and the main prompt, with cache markers on the second and third, and the identity block switches when an append option is given. | chunk-48dbct1s.js: "Je='x-anthropic-billing-header: cc_version=${D}; cc_entrypoint=${U};"; research/register.md, the system prompt options row | in |
| **R13** | `--system-prompt` and `--system-prompt-file` replace the main prompt; given both, the file's text without its final LF, a blank line and the option's text; a text of white space alone makes no request fail. | chunk-ht86dyvc.js: "new wi("--system-prompt <prompt>","System prompt to use for the session")"; changelog 2.1.353: "Fixed every turn failing with a 400 error when the system prompt was only whitespace" | in |
| **R14** | `--append-system-prompt` and `--append-system-prompt-file` add a blank line and their text after the main prompt; given both, the file's text comes first. | chunk-ht86dyvc.js: "new wi("--append-system-prompt <prompt>","Add text to the end of the default system prompt")" | in |
| **R15** | A missing system prompt file exits 1 (f01/R11) before any request with the recorded message, an unreadable one with its read error, and an empty argument, CRLF and a byte order mark are handled as recorded. | chunk-8wnzpmd9.js: "Error: System prompt file not found: ${Oo(e.systemPromptFile)}"; research/register.md, the system prompt file inputs row | in |
| **R16** | `--exclude-dynamic-system-prompt-sections` moves the per-machine sections from the system prompt into the first user message. | chunk-ht86dyvc.js: "Move per-machine sections (cwd, env info, memory paths, git status) from the system prompt" | in |
| **R17** | `--system-prompt-snapshot` records the system prompt once per conversation and reuses it on every request and resume, and the sub-agent switch does the same for sub-agents. | chunk-ht86dyvc.js: "Record the system prompt once per conversation and reuse it verbatim on every request" | in |
| **R18** | `--append-subagent-system-prompt` and its file form append text to every sub-agent's system prompt in print mode (f01/R12), with the recorded message for a missing file. | chunk-ht86dyvc.js: "Append a system prompt to every Task-tool subagent's system prompt, propagated to nested subagents" | in |
| **R19** | `includeGitInstructions` and its environment switch include or leave out the built-in commit and pull request instructions of the system prompt. | chunk-w5hzhzjk.js: "Include built-in commit and PR workflow instructions in Claude's system prompt (default: true)" | in |
| **R20** | The environment message names the working directory, whether it is a git repository, the added working directories, the platform and the Model, and is sent as the reference sends it. | chunk-apeq4vjx.js: "Is a git repository: ${e.isGitRepo}"; chunk-apeq4vjx.js: "You are powered by the model named ${e.marketingName}. The exact model ID is" | in |
| **R21** | In a repository the first user message carries a git context reminder with the current branch, the main branch, the git user, the short status and the recent commits; outside one there is none. | chunk-apeq4vjx.js: "'Current branch: ${Me}','Main branch (you will usually use this for PRs): $"; research/register.md, the environment context, git and `--add-dir` row | in |
| **R22** | A Session reopened in another working directory keeps its first environment message and appends an environment update naming the new directory and the old one, with the cache marker. | chunk-apeq4vjx.js: "$gr="# Environment update""; research/register.md, the environment context row; ADR 0048 | in |
| **R23** | Every prompt source (argument, stdin, both, a stream-json record; f01/R12, f01/R23) gives the first user message the same shape: the instructions reminder, the attribution reminder and one prompt block; later records carry no reminders. | chunk-5j9ffekg.js: "WNi="Codebase and user instructions are shown below."; research/register.md, the prompt sources row | in |
| **R24** | An `@file` mention in a submitted prompt attaches a text file inside or outside the workspace as a `Read` call and its numbered result before the prompt; a short PDF is attached whole and a longer one by its first 10 pages; another binary file and a missing file attach nothing, and neither do some links that lead outside the project unless a `Read` allow rule names their target; and a file over the size limit gives a notice. | chunk-apeq4vjx.js: "type:"file",filename:e,displayPath:e,isFromElsewhere:!0"; changelog 2.1.347: "opens short PDFs that you @-mention, reads the first 10 pages of long ones"; changelog 2.1.354: "Changed @-mentions to leave out some symlinks that lead outside the project"; research/register.md, the `@file` mentions rows | in |
| **R25** | Mentions with line ranges, quoted paths, folders, several mentions and mentions in stream-json records (f01/R23) attach what the reference attaches, within its byte and token limits. | chunk-apeq4vjx.js: "type:"file",filename:e,displayPath:e,isFromElsewhere:!0"; research/register.md, the `@file` mentions across inputs row | in |
| **R26** | The file-mention switch and the attachment switch turn off the attachments of mentions and of queued messages. | chunk-6093n5wj.js: "let V=!r.CLAUDE_CODE_DISABLE_FILE_MENTIONS"; chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ATTACHMENTS:()=>wr" | in |
| **R27** | The token usage switch adds a token usage attachment to the context. | chunk-apeq4vjx.js: "if(!r.CLAUDE_CODE_ENABLE_TOKEN_USAGE_ATTACHMENT)return[]" | in |
| **R28** | A request marks the identity block, the main prompt and one message block for the prompt cache, in the places recorded for a first request, a tool loop, a fork, a continuation and an empty stream-json record. | chunk-apeq4vjx.js: "v.cache===!0&&{cache_control:{type:"ephemeral"}}"; research/register.md, the message cache marker and cache marker rows | in |
| **R29** | The prompt caching switches, the general one and one per Model family, remove every cache marker, and send the environment message as a plain string. | chunk-gw03y702.js: "DISABLE_PROMPT_CACHING:()=>kO"; research/register.md, the cache family switches row | in |
| **R30** | The prompt cache lifetime of the main conversation and of sub-agents is 5 minutes or 1 hour, chosen by the settings, the environment variables and the account, as the reference chooses it. | chunk-w5hzhzjk.js: "promptCacheTtl:()=>B(Ybn).optional().catch(void 0).describe('Prompt cache TTL for the main conversation" | in |
| **R31** | A print run (f01/R12) that continues a Session with another Model sends the recorded notice of the Model change in the context of the next request. | chunk-apeq4vjx.js: "You are powered by the model named ${e.marketingName}. The exact model ID is"; research/register.md, the resume model attribution row | in |
| **R32** | `/memory` opens the Memory panel with the loaded instruction files, the user and project instruction rows, the auto-memory switch and the folder row; Esc prints `Closed memory`, and the panel sends no request. | chunk-apeq4vjx.js: "type:"local-jsx",name:"memory",description:"Edit CLAUDE.md files and memory settings""; chunk-tbb2gk8r.js: "onCancel:()=>{b("Closed memory"" | in; Deviates: ADR 0055 |
| **R33** | Enter on a file row of the Memory panel opens that file in the editor of `$VISUAL` or `$EDITOR`, creating an empty file when it is missing. | chunk-apeq4vjx.js: "type:"local-jsx",name:"memory",description:"Edit CLAUDE.md files and memory settings""; research/register.md, the `/memory` on an empty workspace row | in; Deviates: ADR 0026 |
| **R34** | `/context` and `/context all` draw the context usage grid, the categories and the memory files, counting through the Provider's token-count endpoint and sending no Messages request. | chunk-apeq4vjx.js: "type:"local",name:"context",supportsNonInteractive:!0,description:"Show current context usage""; research/register.md, the `/memory` and `/context` row | in; Deviates: ADR 0055 |
| **R35** | `/compact [instructions]` sends one summarization request to the active Model and makes the next request start with the summary in place of the earlier turns; the fullscreen renderer keeps the earlier Turns on the screen, the classic renderer leaves them in the scrollback, and screen-reader mode replaces them with a `Conversation compacted (ctrl+o for the summary)` line and a line that says where the earlier messages are saved. The next request names the loaded skills that were cut short, holds the Session's plan, and does not tell the Model to go on with its last task. | chunk-apeq4vjx.js: "type:"local",name:"compact",description:"Free up context by summarizing the conversation so far""; changelog 2.1.352: "they now stay in scrollback, except in screen reader mode"; changelog 2.1.347: "Fixed Claude being told to carry on with its last task and ask you nothing"; changelog 2.1.347: "Claude is told which skills were cut short, so that it can load them again"; chunk-apeq4vjx.js: "A plan file exists from plan mode at: ${e.planFilePath}"; research/register.md, the `/compact` row | in; Deviates: ADR 0026 |
| **R36** | `/compact` with too little conversation, or a failed summary, reports the recorded message and leaves the history intact, and the compaction switch disables the command. | chunk-apeq4vjx.js: "JQe="Not enough messages to compact.""; chunk-apeq4vjx.js: "isEnabled:()=>!Ie(process.env.DISABLE_COMPACT)" | in |
| **R37** | The conversation compacts itself when the context fills, at the window that the settings, the environment variables and the Model give, unless automatic compaction is off; code and non-English text do not delay it, and a conversation that is too long for one request is brought below the limit or ends with a message that says why not, without a request where the client can tell before. | chunk-w5hzhzjk.js: "autoCompactEnabled:()=>M().optional().describe("Automatically compact conversation when context fills")"; changelog 2.1.353: "it no longer starts too late with code or non-English text"; changelog 2.1.352: "Fixed one very long message making every later message fail with"; chunk-apeq4vjx.js: "return{level:"blocked",pctLeft:Q}" | in; Deviates: ADR 0114 |
| **R38** | `/autocompact` and `--autocompact` set how full the context gets before it is summarized, `auto` or at least 100k tokens, and the command saves it for the running Model. | chunk-ht86dyvc.js: "Auto-compact window size (auto, or at least 100k tokens)"; chunk-apeq4vjx.js: "name:"autocompact",description:"Set how full the context gets before auto-summarizing""; chunk-w5hzhzjk.js: "Auto-compact window for this model, in tokens (at least 100000)" | in |
| **R39** | A long conversation is compacted while the Session is idle, or before the first message of a resume whose prompt cache expired, unless `idleCompaction` is false, and not again after a compaction that freed almost nothing. | chunk-w5hzhzjk.js: "stop Claude Code from compacting a long conversation while the session is idle"; changelog 2.1.353: "Fixed idle compaction repeating after every pause, while freeing almost nothing"; changelog 2.1.349: "on your return after you had turned idle compaction off" | in |
| **R40** | With automatic compaction on, `precomputeCompactionEnabled` prepares the summary in the background before it is needed. | chunk-w5hzhzjk.js: "Precompute the compaction summary in the background before it is needed." | Withdrawn (2027-01-01: not-copied: not applicable, product-parity/D46) |
| **R41** | The compaction settings that a desktop host sends in the flag settings (the answer to its compaction offer, a raised threshold, the precompute start); they wait for Ryuzi's own hosts (product-parity/D5, product-parity/D17, ADR 0076). | chunk-w5hzhzjk.js: "@internal Read from the flag settings only, in Claude Desktop's Code tab" | deferred: server and web-app phase |
| **R42** | Auto memory: the model reads the `MEMORY.md` index of the project's auto-memory folder into the context, as memory and not as instructions to follow, and saves memories there, as `autoMemoryEnabled`, `autoMemoryDirectory` and the auto-memory switches allow, in an open and a resumed Session too; a save overwrites nothing that the Model has not read or that another Session added, and the shell shows what was recalled and saved. | chunk-11k9jjvb.js: "var w="MEMORY.md",_="Index of saved memories""; chunk-w5hzhzjk.js: "Enable auto-memory for this project."; changelog 2.1.348: "`MEMORY.md` is no longer presented to Claude as instructions it must follow exactly"; changelog 2.1.347: "Fixed Claude overwriting saved memories that it hadn't read" | in |
| **R43** | `/pause-memory` (aliases `/memory-pause` and `/toggle-memory`), which this build registers with `isEnabled:()=>!1`, so that no user or script can reach it. | chunk-apeq4vjx.js: "type:"local",name:"pause-memory",aliases:["memory-pause","toggle-memory"]" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R44** | `autoDreamEnabled` turns the background consolidation of saved memories on or off. | chunk-w5hzhzjk.js: "Enable background memory consolidation (auto-dream)." | in; Deviates: ADR 0077 |
| **R45** | Account, organization and team memory: memory stores kept by the vendor's services, synchronized with the Session, and their host-specific variants; they wait for Ryuzi's own server (product-parity/D5, ADR 0076). | chunk-jr8btpsj.js: "function ui(){if(r.CLAUDE_CODE_DISABLE_ORG_MEMORY)return!1" | deferred: server and web-app phase |
| **R46** | `/init` starts a prompt that analyses the codebase and writes a new instruction file. | chunk-apeq4vjx.js: "type:"prompt",name:"init""; chunk-apeq4vjx.js: "Initialize a new CLAUDE.md file with codebase documentation" | in; Deviates: ADR 0026 |
| **R47** | Internal switches of the system prompt, the prompt cache, compaction and memory that change no behaviour a user or a script can observe: feature-flag overrides, a lean prompt, prefix normalization, cache eviction, a precompaction skip, the disabled context management beta, the state handed to a background Session, a memory survey and a resume cache warm-up. | chunk-gw03y702.js: "CLAUDE_CODE_SYSTEM_PROMPT_FEATURE_FLAG:()=>EI" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R48** | After a permission prompt first adds a folder to the Session's working directories, the next request ends with an environment update that names the folder, with the cache marker, kept as a plain string in later requests; a repeated grant and an `--add-dir` folder add none. | chunk-apeq4vjx.js: "if(g.added.length>0)s.push("Additional working directories added:""; ADR 0048 | in |
| **R49** | The `attribution` setting (and the deprecated `includeCoAuthoredBy`) sets the attribution text the Model adds to git commits and pull requests, and `CLAUDE_CODE_SUPPRESS_SESSION_ATTRIBUTION` leaves out the Session link. | chunk-w5hzhzjk.js: ",attribution:()=>{let l=u({commit:n().optional().describe("Attribution text for git commits, including any" | in |
| **R50** | `/cd <path>` moves the Session to another working directory, whose instructions, settings, permission rules, hooks, skills, commands and tool servers then apply in place of the old project's, to sub-agents too. | chunk-apeq4vjx.js: "name:"cd",description:"Move this session to a new working directory",argumentHint:"<path>"},wKn=Gus"; changelog 2.1.348: "Fixed subagents not getting the new folder's `CLAUDE.md` after a `/cd`" | in |
| **R51** | The `language` setting names the language of Claude's replies and of voice dictation. | chunk-w5hzhzjk.js: ",language:()=>n().optional().describe('Preferred language for Claude responses and voice dictation (e.g." | in |
| **R52** | With auto memory on, a `MEMORY.md` over 200 lines or 25 KB raises a warning at start and a line in `/status`. | changelog 2.1.354: "when auto memory's `MEMORY.md` is over its 200-line or 25KB load limit" | in |
| **R53** | With its variable set, `/init` starts a guided flow that first asks which instruction files, skills and hooks to set up, then looks at the codebase, proposes them and writes what was approved. | chunk-apeq4vjx.js: "function Bps(){return r.CLAUDE_CODE_NEW_INIT" | in; Deviates: ADR 0026 |

Acceptance examples:

- R1: Given a workspace `AGENTS.md`, a parent `AGENTS.md` and `~/.ryuzi/AGENTS.md`, when `ryuzi -p` sends its request, then the first user message starts with one reminder that lists the user file, the parent's and the workspace's in that order, as `tests/fixtures/context/ancestor-local-user-print.json` records with the file names of ADR 0026.
- R4: Given a project `AGENTS.md` that imports `../outside.md`, when the interactive shell starts in a trusted workspace, then the external-imports dialog shows with No focused, and Esc writes approval false and warning true into the project's entry.
- R13: Given `--system-prompt-file p.txt` holding `FILE\n` and `--system-prompt OPT`, when the request is sent, then the third system block is `FILE`, a blank line and `OPT`.
- R15: Given `--system-prompt-file missing.txt`, when it runs, then stderr is `Error: System prompt file not found: missing.txt` with the reference's path form, the exit status is 1, and no request is sent.
- R29: Given the general caching switch set to `1`, when the request is sent, then it carries no `cache_control`, and the environment message is a plain string.
- R4: Given a project `AGENTS.md` that imports a link whose target lies outside the project, when the shell starts, then the same dialog shows, and only Yes sends the target.
- R35: Given two finished Turns, when `/compact` runs, then one summarization request goes to the active Model, and the next request starts with the summary message and leaves out the earlier prompts and replies.

Notes on the rows:

- The record shapes that this family's behaviour writes (`system/compact_boundary`, `instruction_size_warning`, `memory_recall`, `memory_saved`, `file_attachments_missing`, `file_snapshot`) are F01's (f01/R35). The hook events `PreCompact`, `PostCompact` and `InstructionsLoaded` are F10's.
- The mention selector, its list and its keys are F03's; R24 and R25 own only what a submitted mention attaches to the request.
- The grant of a folder at a permission prompt, and `--add-dir` itself, are F09's (added directories). R20 owns the environment message that names the added directories, and R48 the environment update that a grant adds to the next request (environment information, by the run's specific-scope rule).
- R12 to R18 own the joins, the block places and the messages; the text of the main prompt and of the identity lines is Ryuzi's own (ADR 0025, ADR 0044).
- The `/compact` request and the `/context` counts carry Session content, so the history dispatch rule of the root spec applies to them; the consent itself is F04's.

## Current state

The survey of 2026-12-17 traced 43 capabilities over F07 and F09 (notes in the run's research folder of the main checkout, `ref-f07-f09.md` and its detail file). For F07:

- The instruction walk, the rules folder, imports, the external-imports approval, the child folder's file after a `Read`, the two instruction switches under Ryuzi's names, the environment message, the git context reminder, the system field and its four options, the reminders of each prompt source, mention attachments, cache markers, `/context` and `/compact` are built and pinned by `apps/cli/tests/context.rs`, `apps/cli/tests/terminal_context.rs`, `apps/cli/tests/terminal_compaction.rs` and `apps/cli/tests/terminal_discovery.rs`.
- `/memory` is a read-only viewer, as ADR 0055 first decided: no editing, no auto-memory switch and no folder opener. ADR 0077 (the owner, 2026-12-18) has editing, the switch and the folder row built as the comparator does.
- Ryuzi has no automatic compaction (ADR 0055 reserves no compaction buffer in `/context`, but does not rule automatic compaction out), no auto memory and no auto-dream (ADR 0055 ruled them out, and ADR 0077 has them built), no `/init` run (the command is listed, and its run does nothing), no prompt caching switch and no prompt cache lifetime setting. `--exclude-dynamic-system-prompt-sections`, `--system-prompt-snapshot`, `--autocompact`, `--append-subagent-system-prompt` and `--instruction-dirs` are parsed or shown in help only.
- The settings keys of this family (`claudeMdExcludes`, `claudeMd`, `includeGitInstructions`, `autoCompactEnabled`, `autoMemoryEnabled` and the others of the surface list) are in Ryuzi's key-order list only, with no behaviour.
- The verbatim register part of this family is [research/register.md](research/register.md). The old interaction contract has no F07 part.

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- The file names of the reference map to Ryuzi's names by ADR 0026: `CLAUDE.md` to `AGENTS.md`, `.claude/CLAUDE.md` to `.ryuzi/AGENTS.md`, `CLAUDE.local.md` to `AGENTS.local.md`, `.claude/rules/` to `.ryuzi/rules/`, the profile's `CLAUDE.md` to `~/.ryuzi/AGENTS.md`, `CLAUDE_CODE_DISABLE_CLAUDE_MDS` to `RYUZI_DISABLE_AGENTS_MDS` and `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD` to `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD`. The approval flags map by ADR 0043 to `hasAgentsMdExternalIncludesApproved` and `hasAgentsMdExternalIncludesWarningShown`.
- The import depth is 4: the file at depth 5 is not loaded (`tests/fixtures/context/imports-and-rules-print.json`).
- The system field has 3 blocks: no cache marker on the first, an ephemeral marker on the second and the third (ADR 0044).

## Approaches considered

1. **One row per observable capability, with the switches of one behaviour grouped (chosen).** The six caching switches share R29, the four compaction variables share R37, and each group can be delivered and ticketed as one piece. The surface list still names every key and variable.
2. One row per setting key and environment variable. Rejected: about 80 rows that differ only in a name, and tickets that cut one behaviour many ways.
3. Leaving the tool results that the old register measured under F07 (`Read`, `Grep`, `Glob`, `ToolSearch`) in this family. Rejected: the root spec gives every tool to F08 (product-parity, "Ownership in practice"), and F07 comes before F08 only for the subjects F07 names.

## Design

### Ownership in this family

- F07's options are the root options whose effect is the system prompt, the instruction files or compaction: `--system-prompt`, `--system-prompt-file`, `--append-system-prompt`, `--append-system-prompt-file`, `--exclude-dynamic-system-prompt-sections`, `--system-prompt-snapshot`, `--append-subagent-system-prompt`, `--append-subagent-system-prompt-file`, `--autocompact` and `--instruction-dirs`. `--add-dir` and `--project-config-root` are F09's (added directories, settings sources), `--file` is F14's (files downloaded from the vendor's service), `--prefill` is F02's (the composer).
- `--bare` is a root option, and the run's ownership rules give every root option of that kind to F01, so F07 does not list it; R6 and R42 hold its effect on instruction files and auto memory. Where a row of this family uses an F01 option (`-p`, `--input-format stream-json`) or the exit status, it cites the F01 row (f01/R11, f01/R12, f01/R23).
- The setting keys and environment variables of this family are those whose behaviour is instruction files, the system prompt, attachments, the prompt cache, compaction or memory (D7). The task budget reminder (`totalTokensReminder` and its variables) is F05's (turn limits and budgets), `attribution` and `includeCoAuthoredBy` are F08's (commits and pull requests), `respectGitignore` and `fileSuggestion` are F03's (the mention selector), and `CLAUDE_CODE_DISABLE_1M_CONTEXT` is F04's (Model selection).
- Every message subtype is F01's (f01/R35), every hook event F10's, every keybinding action F02's, and every tool F08's, the memory store tools included.

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F07 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- A file the reference reads under a `CLAUDE` name is read by Ryuzi under the `AGENTS` name of Constraints, never under the `CLAUDE` name (ADR 0026). Where a directory holds both names, the reference sends `CLAUDE.md` and Ryuzi sends `AGENTS.md`.
- A row marked `Deviates: ADR 0055` keeps only the parts of that ADR that ADR 0077 leaves standing: R32 omits the Memory panel's documentation link (D14), and R34 shows the `Reference window` row of `/context` (D4). Editing (R33), auto memory (R42) and auto-dream (R44) follow the comparator (ADR 0077). Each ledger row states what the reference does and what Ryuzi lacks.
- A drop of an import (missing, in code, beyond depth 4, cyclic) gives no notice anywhere, as in the reference.
- A context request that `/compact` or `/context` sends goes to the selected Provider only, under the root spec's history dispatch rule; a Provider without a token-count endpoint gets a local estimate labelled as one (ADR 0026).
- A fixture that records a case no Ryuzi test compares leaves its row `partial` or `measured`, with the fixture named in the gap.

## Testing decisions

- The seams are AS1 and AS3 of the root spec: the executable with argv, pipes and a fresh profile, observed through the request that the mock Provider records. The Memory panel, `/context`, `/compact`, the external-imports dialog and the `Loaded` row are observed at AS2 on conhost (ADR 0001).
- The requests are compared with the fixtures under `tests/fixtures/context/`, after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025).
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 31 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 31.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | The tool results that the old register lists under F07 (`Read`, `Grep`, `Glob`, `ToolSearch`) are F08's, and the memory store tools too, because every tool is F08's | F08; F07 | F08 | agent's call |
| D2 | `--bare` is F01's, by the run's ownership rule for root options (verification, 2026-12-18); F07 lists it under its boundary items | F01; F04; F07 | F01 | agent's call |
| D3 | The hook events `PreCompact`, `PostCompact` and `InstructionsLoaded` are F10's, because hook events are F10's subject and their behaviour is running a hook | F10; F07 | F10 | agent's call |
| D4 | Editing (R33), auto memory and the panel's auto-memory rows (R42, R32) and auto-dream (R44) are built as the comparator builds them, so R33, R42 and R44 lose `Deviates: ADR 0055` (ADR 0077; asked on 2026-12-18 whether to build tickets 29 to 31 one-to-one and amend ADR 0055, the owner answered "ya semua", yes, all of them); R34 keeps it, because the ruling leaves the `Reference window` row of the context report as ADR 0055 decided | build one-to-one and amend ADR 0055; keep ADR 0055's read-only viewer | build one-to-one | user |
| D5 | The compaction settings read only from a desktop host's flag settings (R41) are `deferred: server and web-app phase` | deferred; not-copied | deferred | agent's call |
| D6 | Account, organization and team memory, and its host-specific variants (R45), are `deferred: server and web-app phase`, because they depend on the vendor's services | deferred; not-copied: vendor-hosted | deferred | agent's call |
| D7 | The env-var items of F07 are the names of the two env-var searches with `MEMOR`, `COMPACT`, `CLAUDE_MD`, `CACH`, `SYSTEM_PROMPT`, `CONTEXT`, `ATTACH`, `MENTION`, `GIT_INSTR`, `INSTRUCTION`, `DREAM` or `SUMMAR` in them, read one by one; a name whose behaviour is another family's is left to it | this filter, read one by one; every name read | this filter, read one by one | agent's call |
| D8 | The Model change notice after a resume (R31) is F07's, because what changes is the context of the next request; the Model selection itself is F04's | F07; F04 | F07 | agent's call |
| D9 | The prompt cache markers, switches and lifetimes (R28 to R30) are F07's, because they shape the request's context and the old register placed them here | F07; F04; F05 | F07 | agent's call |
| D10 | The internal switches of R47 share one withdrawn row under product-parity/D23 | one grouped row; one row each | one grouped row | agent's call |
| D11 | The environment update after a folder granted at a permission prompt (R48) is F07's, because the scope column of F07 names the environment information and F09's names added directories; the verification moved it here from F09 | F07; F09 | F07 | agent's call |
| D12 | `/pause-memory` (R43) is withdrawn as `not-copied: not applicable`, because this build registers it with `isEnabled:()=>!1` (product-parity/D46) | withdrawn; in with the deviation | withdrawn | agent's call |
| D13 | R33 is `in; Deviates: ADR 0026`, as R46 is, because Enter creates and opens the file under the `AGENTS.md` name of Constraints where the comparator uses `CLAUDE.md` | Deviates: ADR 0026; plain `in` | Deviates: ADR 0026 | agent's call |
| D14 | R32 keeps `Deviates: ADR 0055` for the documentation link alone: the panel omits `Learn more: https://code.claude.com/docs/en/memory`, because it points at the vendor's documentation and Ryuzi has no documentation site; the ruling of D4 names editing and auto memory, not the link | keep the link omitted; show the vendor's link; show a link of Ryuzi's own | keep it omitted | agent's call |
| D15 | Ryuzi has no flag service, so auto-dream (R44) behaves as the comparator does when its vendor flag `tengu_onyx_plover` marks the feature available and not enabled: the panel shows the `Auto-dream` row, `autoDreamEnabled` decides, unset means off, and the thresholds are the comparator's defaults, 24 hours and 5 sessions. This departs from the vendor-flag precedent of f06 D13 (withdraw a flag-gated item no user can turn on), because the owner's ruling of D4 names auto-dream | available and off by default; available and on by default; never available, so withdrawn under product-parity/D46 | available and off by default | agent's call |
| D16 | The summary that is prepared while the user works (R40) is withdrawn under product-parity/D46: the reference starts it, and shows its row in `/config`, only when the vendor's flag `tengu_sepia_moth` is on, which defaults off and which nobody can turn on locally. The key `precomputeCompactionEnabled` keeps one effect without the flag, on the idle summary, so R39 owns the key. D15 is no precedent, because the owner named auto-dream and nobody named this | withdrawn; in | withdrawn | agent's call |
| D17 | The rows R1, R2, R3, R4, R13, R24, R35, R37, R39, R42 and R50 say what the changelog from 2.1.339 to 2.1.354 changed, and R52 is new (product-parity/D50). Of these, R1, R2, R3, R13, R24 and R35 were delivered; their ledger rows are `partial` and name the entry until its ticket lands | follow the changelog; stay on 2.1.337 | follow the changelog | agent's call |
| D18 | The guided `/init` (R53) is a requirement of this family: a user turns it on with `CLAUDE_CODE_NEW_INIT`, so product-parity/D46 does not cover it. The variable moves here from f02/R72, which had it as a switch without visible behaviour | in; withdrawn | in | agent's call |
| D19 | The external-imports dialog leaves the row of the reference's security link blank, so R4 is `in; Deviates: ADR 0023`. ADR 0023 took the vendor's link out of the trust dialog for the same reason, and D14 out of the Memory panel. It holds until Ryuzi has a documentation site | leave it blank; print the vendor's address as text | leave it blank | agent's call |
| D20 | R2, R10 and R38 name parts of 2.1.337 that the first reading had left out: the profile's rules folder, `/status` and the limits that grow with the window, and the window saved for one Model | in these rows; rows of their own | in these rows | agent's call |
| D21 | R35 and R37 name two more parts of 2.1.337 (2027-01-01): the Session's plan after a compaction, which the recording shows and F01 had passed on, and the limit from which the client sends no request, which `CLAUDE_CODE_BLOCKING_LIMIT_OVERRIDE` sets | in these rows; rows of their own | in these rows | agent's call |
| D22 | `ENABLE_PROMPT_CACHING_1H_BEDROCK` acts on Amazon Bedrock alone, and the cloud platforms are `deferred: after the first release` (product-parity/D52). It stays under R30 in the surface list, does not keep the row open, and ticket 32 holds it until the platform is built | leave it out of R30's proof; keep R30 partial until the platform exists | leave it out | agent's call |
| D23 | Ryuzi compacts at the threshold for every Model whose window it knows (R37). 2.1.358 leaves the Claude 4.5 Models out when no window is chosen, and compacts them only after a refusal ([ADR 0114](../../adr/0114-compact-early-for-every-model-whose-window-is-known.md)) | every Model whose window is known; the same exception as the reference | every Model whose window is known | owner ruling, 2027-01-02 |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 31).
- The names under which Ryuzi offers the prompt caching switches (R29), within ADR 0004's namespace rule.

## Out of scope

- The tools that read or search files and their results: F08.
- The mention selector and the slash command menu: F03.
- Settings sources, managed policy, added directories and workspace trust: F09. R9 owns only what the managed `claudeMd` value adds to the context.
- Session persistence, resume, fork and rewind, including summarize from a message: F06.

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md)
- ADRs: [0004](../../adr/0004-own-profile-and-environment-namespace.md), [0025](../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md), [0026](../../adr/0026-read-agents-md-where-the-comparator-reads-claude-md.md), [0043](../../adr/0043-approve-external-imports-as-the-comparator-does.md), [0044](../../adr/0044-shape-the-system-field-as-the-comparator-does.md), [0048](../../adr/0048-announce-a-changed-working-directory-with-the-comparators-update.md), [0055](../../adr/0055-keep-inspection-read-only-and-grants-explicit.md), [0077](../../adr/0077-build-memory-editing-auto-memory-and-auto-dream-as-the-comparator-does.md)
