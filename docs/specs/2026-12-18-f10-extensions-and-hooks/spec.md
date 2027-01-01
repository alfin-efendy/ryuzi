---
title: "F10 Extensions and hooks: hooks and hook events, skills, custom commands, plugins and marketplaces, output styles and agent files"
spec_id: f10-extensions-and-hooks
status: approved
size: standard
created: 2026-12-18
approved: "2026-12-18 by alfin-efendy (delegated to Claude)"
approved_digest: "sha256:a6924a67840b037471370448ecdfdd1f9860a07ffd8099fa525c636b73097ca8"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F10 Extensions and hooks: hooks and hook events, skills, custom commands, plugins and marketplaces, output styles and agent files

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F10: hooks and their 35 events, skills and the Skill tool, custom commands as contributions, plugins and their marketplaces with the `plugin` subcommands, output styles, and agent files as contributions. Each capability is one requirement row with its reference evidence and its scope. The state of each row (delivered, partial, measured or unmeasured) and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As an extension user, I can discover, activate, reload and remove a contribution without sacrificing built-in commands." Its distinguishing observation: "Discovery alone runs nothing. A failing hook is contained; a disabled, stale or removed contribution cannot still execute."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic".

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids and paths of the verbatim register and contract parts.

## Goals, non-goals, anti-goals

- Goal: every F10 item that the extraction method of the root spec returns is owned by one row here.
- Goal: an extension user can tell from the ledger which hook events, skill features, plugin commands and output styles Ryuzi matches today.
- Non-goal: closing a gap or measuring the reference again. Rows without a measurement stay `unmeasured`.
- Non-goal: the trust gate for a workspace's hooks (`f09/R38`), the records that report hook events (`f01/R26`), the tool servers a plugin declares (F11), and what an agent type does once it runs (F12).
- Anti-goal: a contribution that runs because it was discovered. Discovery lists names and origins; running is a separate step that the row of the contribution names.

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | Hooks are declared under `hooks` in the user, project and local settings files, the `--settings` source, managed settings and a plugin's `hooks/hooks.json`, grouped by event, then by matcher, then as a list of hooks. | chunk-w5hzhzjk.js: "hooks:()=>fe(()=>iJ()).describe("Custom commands to run before/after tool executions"),worktree:()=>u({symlink"; chunk-w5hzhzjk.js: "hooks:P(fKe()).describe("List of hooks to execute when the matcher matches")" | in |
| **R2** | A `command` hook runs its shell command, or the executable of its `args` exec form, in the workspace with the event's JSON on stdin, within its `timeout` (600 s by default) and a heartbeat while it runs; exit 0 goes on, exit 2 blocks with stderr fed back, and any other exit is a non-blocking error. | chunk-w5hzhzjk.js: "command:n().describe("Shell command to execute"),args:P(n()).optional().describe("Argument list for exec form."; chunk-gw03y702.js: "CLAUDE_CODE_HOOK_HEARTBEAT_INTERVAL_MS:()=>jx,CLAUDE_CODE_HO"; research/register.md, the timed-out and missing hook commands row of wave 7 | in; Deviates: ADR 0046 |
| **R3** | A hook's JSON stdout is read through the common keys `continue`, `stopReason`, `suppressOutput`, `systemMessage`, `decision` and `reason`, and through the `hookSpecificOutput` members of its event. | chunk-56csbrsp.js: "continue:M().describe("Whether Claude should continue after hook (default: true)").optional(),suppressOutput:M().describe("Hide" | in |
| **R4** | A group's matcher selects tool events by tool name as the reference reads it (absent, empty or `*` for all, a list of names split at the bar character, otherwise a regular expression), and the session events by their source. | chunk-w5hzhzjk.js: "matcher:n().optional().describe('String pattern to match (e.g. tool names like "Write")'),hooks:P(fKe()).describe("List"; research/interaction-contract.md, "Tool hook matchers and the Stop hook" | in; Deviates: ADR 0067 |
| **R5** | PreToolUse runs before a tool call; its `permissionDecision` (`allow`, `deny`, `ask`) and reason, `updatedInput` and `additionalContext` act on the call as the reference orders them against permission rules. | chunk-j0xdkw92.js: "PreToolUse:{summary:"Before tool execution",description:"; chunk-56csbrsp.js: "permissionDecision:K().optional(),permissionDecisionReason:n().optional(),updatedInput:Te(n(),ce()).optional(),additionalContext:n().optional(),perm" | in |
| **R6** | PostToolUse runs after a tool result and PostToolUseFailure after a failed call; their `additionalContext`, block decision and updated tool output reach the next request. | chunk-j0xdkw92.js: "PostToolUse:{summary:"After tool execution",description:"; chunk-j0xdkw92.js: "PostToolUseFailure:{summary:"After tool execution fails",description:" | in |
| **R7** | PostToolBatch runs once after a batch of tool calls resolves. | chunk-j0xdkw92.js: "PostToolBatch:{summary:"After a batch of tool calls resolves",description:" | in |
| **R8** | UserPromptSubmit runs when a prompt is submitted and can block it or add context; UserPromptExpansion runs when a typed slash command expands into a prompt. | chunk-j0xdkw92.js: "UserPromptSubmit:{summary:"When the user submits a prompt",description:"; chunk-j0xdkw92.js: "UserPromptExpansion:{summary:"When a user-typed slash command expands into a prompt",description:" | in |
| **R9** | SessionStart runs at start-up, resume, clear and compaction with its source, and its stdout or `additionalContext` opens the first request's context. | chunk-j0xdkw92.js: "SessionStart:{summary:"When a new session is started",description:"; research/register.md, the SessionStart rows of 2026-12-15 and 2026-12-16 | in |
| **R10** | SessionEnd runs when a session ends, within the time `CLAUDE_CODE_SESSIONEND_HOOKS_TIMEOUT_MS` allows. | chunk-j0xdkw92.js: "SessionEnd:{summary:"When a session is ending",description:"; chunk-gw03y702.js: "CLAUDE_CODE_SESSIONEND_HOOKS_TIMEOUT_MS:()=>ZN,CLAUDE_CODE_S" | in |
| **R11** | Stop runs before a reply concludes and can block it with `stop_hook_active` set on the next run, up to the consecutive-block cap that `CLAUDE_CODE_STOP_HOOK_BLOCK_CAP` changes; StopFailure runs when the turn ends on an API error. | chunk-j0xdkw92.js: "Stop:{summary:"Right before Claude concludes its response",description:"; chunk-j0xdkw92.js: "StopFailure:{summary:"When the turn ends due to an API error",description:"Fires"; chunk-gw03y702.js: "CLAUDE_CODE_STOP_HOOK_BLOCK_CAP:()=>$N,CLAUDE_CODE_SUBPROCES" | in; Deviates: ADR 0068 |
| **R12** | SubagentStart and SubagentStop run when a sub-agent starts and before it concludes, and SubagentStop can block it as Stop does. | chunk-j0xdkw92.js: "SubagentStart:{summary:"When a subagent (Agent tool call) is started",description:"; chunk-j0xdkw92.js: "SubagentStop:{summary:"Right before a subagent (Agent tool call) concludes its" | in |
| **R13** | PreCompact and PostCompact run before and after a compaction, manual or automatic. | chunk-j0xdkw92.js: "PreCompact:{summary:"Before conversation compaction",description:"; chunk-j0xdkw92.js: "PostCompact:{summary:"After conversation compaction",description:" | in |
| **R14** | Notification runs when a notification is sent, unless `CLAUDE_CODE_DISABLE_PERMISSION_PROMPT_NOTIFY_HOOKS` stops it for permission prompts; PermissionRequest runs when a permission dialog shows and PermissionDenied when auto mode denies a call. | chunk-j0xdkw92.js: "Notification:{summary:"When notifications are sent",description:"; chunk-j0xdkw92.js: "PermissionRequest:{summary:"When a permission dialog is displayed",description:"; chunk-j0xdkw92.js: "PermissionDenied:{summary:"After auto mode denies a tool call",description:" | in |
| **R15** | Interrupt runs when the main conversation's turn is interrupted. | chunk-j0xdkw92.js: "Interrupt:{summary:"When the main conversation's turn is interrupted",description:" | in |
| **R16** | PreModelSwitch runs before a requested model switch and PostModelSwitch after the session's model changes. | chunk-j0xdkw92.js: "PreModelSwitch:{summary:"Before a requested model switch (/model, model picker, set_model)",description:"; chunk-j0xdkw92.js: "PostModelSwitch:{summary:"After the session model changes (any cause)",description:" | in |
| **R17** | Setup runs the repository's setup hooks for init and maintenance. | chunk-j0xdkw92.js: "Setup:{summary:"Repo setup hooks for init and maintenance",description:" | in |
| **R18** | Elicitation runs when a tool server asks the user for input and ElicitationResult after the user answers. | chunk-j0xdkw92.js: "Elicitation:{summary:"When an MCP server requests user input (elicitation)",description:"; chunk-j0xdkw92.js: "ElicitationResult:{summary:"After a user responds to an MCP elicitation",description:" | in |
| **R19** | ConfigChange, InstructionsLoaded, CwdChanged, FileChanged and DirectoryAdded run when a configuration file changes, an instruction file loads, the working directory changes, a watched file changes and a working directory is added. | chunk-j0xdkw92.js: "ConfigChange:{summary:"When configuration files change during a session",description:"; chunk-j0xdkw92.js: "InstructionsLoaded:{summary:"When an instruction file (CLAUDE.md or rule) is loaded",description:"; chunk-j0xdkw92.js: "CwdChanged:{summary:"After the working directory changes",description:"; chunk-j0xdkw92.js: "FileChanged:{summary:"When a watched file changes",description:"; chunk-j0xdkw92.js: "DirectoryAdded:{summary:"After a working directory is added mid-session",description:" | in |
| **R20** | MessageDisplay runs while an assistant message's text is displayed. | chunk-j0xdkw92.js: "MessageDisplay:{summary:"While assistant message text is displayed",description:" | in |
| **R21** | PreSkillShellCommand runs before a skill's inline shell command runs. | chunk-j0xdkw92.js: "PreSkillShellCommand:{summary:"Before a skill's inline shell command runs",description:" | in |
| **R22** | TeammateIdle, TaskCreated and TaskCompleted run when a teammate is about to go idle and when a task is created or marked completed. | chunk-j0xdkw92.js: "TeammateIdle:{summary:"When a teammate is about to go idle",description:"; chunk-j0xdkw92.js: "TaskCreated:{summary:"When a task is being created",description:"; chunk-j0xdkw92.js: "TaskCompleted:{summary:"When a task is being marked as completed",description:" | in |
| **R23** | WorktreeCreate and WorktreeRemove create and remove an isolated worktree in place of the built-in git worktree handling. | chunk-j0xdkw92.js: "WorktreeCreate:{summary:"Create an isolated worktree for VCS-agnostic isolation",description:"; chunk-j0xdkw92.js: "WorktreeRemove:{summary:"Remove a previously created worktree",description:" | in |
| **R24** | The `prompt`, `agent`, `http` and `mcp_tool` hook types run a prompt, an agentic verifier, an HTTP POST or a tool server's tool, with `allowedHttpHookUrls` and `httpHookAllowedEnvVars` limiting what an HTTP hook may reach and send. | chunk-w5hzhzjk.js: "x("http").describe("HTTP hook type"),url:n().url().describe("URL to POST the hook input JSON to")"; chunk-w5hzhzjk.js: "allowedHttpHookUrls:()=>P(n()).optional().describe('Allowlist of URL patterns that HTTP hooks may target. Supp" | in |
| **R25** | A command hook's `async`, `asyncRewake`, `once`, `if`, `shell`, `statusMessage` and `onFailure` keys run it in the background, wake the model on exit 2, run it once, filter it, pick its shell, label its spinner and set its failure handling. | chunk-w5hzhzjk.js: "asyncRewake:M().optional().describe("If true, hook runs in background and wakes the model on exit code 2" | in |
| **R26** | In the interactive shell the same hooks run, and their blocks, errors and context are shown in the transcript in the recorded forms. | chunk-apeq4vjx.js: "var hsd=/^(PreToolUse:"; research/register.md, the interactive hook rows of waves 7 to 10 | in |
| **R27** | `disableAllHooks` true stops the hooks of settings files and plugins and the status line command, while the plugins themselves stay loaded. | chunk-w5hzhzjk.js: "disableAllHooks:()=>M().optional().describe("Disable all hooks and statusLine execution: the hooks defined in" | in |
| **R28** | `/hooks` opens a read-only panel that lists the configured hooks by event with their source and command, and opens a hook's detail. | chunk-apeq4vjx.js: "type:"local-jsx",name:"hooks",description:"View hook configurations for tool events",immediate:!0,requires:{wo" | in |
| **R29** | `CLAUDE_CODE_EMIT_STOP_HOOK_EVENTS` and `CLAUDE_CODE_EMIT_USER_PROMPT_SUBMIT_HOOK_EVENTS` make a programmatic run report the start and end of the Stop and UserPromptSubmit hooks. | chunk-gw03y702.js: "CLAUDE_CODE_EMIT_STOP_HOOK_EVENTS:()=>ji,CLAUDE_CODE_EMIT_TO" | in |
| **R30** | A skill's or an agent file's `hooks` front matter registers hooks that apply only while that skill or agent is active. | chunk-pahkf1dq.js: "paths:r().optional().describe("Glob patterns this skill applies to. The skill only loads when the model" | in |
| **R31** | The hidden `edit-hook` subcommand applies one hook edit read as JSON for the editor extension; it serves an editor host (product-parity/D17, ADR 0076). | chunk-sk23fbq3.js: "o.command("edit-hook",{hidden:!0}).allowExcessArguments(!1).description("Apply one hook edit read as JSON from" | deferred: server and web-app phase |
| **R32** | Skills are discovered from the user's and the project's `skills` folders (nested project folders included) and from plugins, one `SKILL.md` per folder, with the recorded precedence and naming. | chunk-0xhmrdt8.js: "let F=C(P,"SKILL.md"),M;try{let _=e.lstatSync(F);if(_.isFile()&&_.nlink>1){p.push({path:C(m,"SKILL.md"),reason"; chunk-w5hzhzjk.js: "skills:()=>Dr().partial().shape.skills,outputStyles:()=>Zn().partial().shape.outputStyles,themes:()=>Xn().part" | in |
| **R33** | The Skill tool is offered with a listing of the available skills within the listing budget (`skillListingBudgetFraction`, `skillListingMaxDescChars`); a call with `skill` and `args` loads the skill's body under `Base directory for this skill:`, and `Skill(<name>)` rules decide the call. | chunk-zd8df33b.js: "name:$n,searchHint:"invoke a slash-command skill",isEnabled(){return!Pm()},backgrounding:"self",maxResultSizeC"; chunk-zd8df33b.js: "skill:n().describe("The name of a skill from the available-skills list. Do not guess"; chunk-w5hzhzjk.js: "skillListingBudgetFraction:()=>T().gt(0).lte(1).optional().describe("Fraction of the context window (in charac" | in |
| **R34** | `/<name> <arguments>` runs a skill or a custom command in the shell and in `-p`, replacing `$ARGUMENTS` and the positional placeholders. | research/register.md, the project skill and command in `-p` row of wave 7; chunk-apeq4vjx.js: "Base directory for this skill: ${Je}" | in |
| **R35** | A skill's front matter `name`, `description`, `argument-hint`, `arguments`, `allowed-tools`, `user-invocable` and `disable-model-invocation` set its name, menu row and hint, its arguments, the tools it may run without a rule, and who may invoke it. | chunk-pahkf1dq.js: ""argument-hint":o().optional().describe("Placeholder text shown after the slash command name.")" | in |
| **R36** | A skill's front matter `model`, `effort`, `shell`, `when_to_use`, `paths`, `disallowed-tools` and `version` set its Model and effort, its shell, its listing guidance, the files that load it and the tools it may not run. | chunk-pahkf1dq.js: "when_to_use:o().optional().describe("Guidance for when the model should reach for this skill."; chunk-pahkf1dq.js: "paths:r().optional().describe("Glob patterns this skill applies to." | in |
| **R37** | A skill with `context: fork` runs in a sub-agent of its `agent` type, in the background when it says so, instead of expanding into the conversation. | chunk-pahkf1dq.js: "context:B(["inline","fork"]).nullable().optional().describe("Where the skill runs:" | in |
| **R38** | Inline shell commands in a skill or a custom command run when it is invoked and their output replaces them, unless `disableSkillShellExecution` turns them off for user, project and plugin sources. | chunk-w5hzhzjk.js: "disableSkillShellExecution:()=>M().optional().describe("Disable inline shell execution in skills and custom sl" | in |
| **R39** | Skills and commands added or changed on disk while the program runs appear without a restart, and `/reload-skills` picks them up at once. | chunk-apeq4vjx.js: "type:"local",name:"reload-skills",description:"Pick up skills added or changed on disk during this session",su"; research/register.md, the skills and commands added while running row of wave 8 | in |
| **R40** | `/skills` opens a panel that lists the available skills with their origin and size and changes a skill's state, which `skillOverrides` records as `on`, `name-only`, `user-invocable-only` or `off`. | chunk-apeq4vjx.js: "type:"local-jsx",name:"skills",description:"List available skills",immediate:!0,thinClientDispatch:"control-re"; chunk-w5hzhzjk.js: "skillOverrides:()=>Te(n(),B(["on","name-only","user-invocable-only","off"])).optional().describe('Per-skill li" | in |
| **R41** | `/skill-doctor` shows which loaded skills are unused and cost context. | chunk-apeq4vjx.js: "type:"local-jsx",name:"skill-doctor",description:"Show which loaded skills are unused and costing context",imm" | in |
| **R42** | The bundled skills are offered unless `disableBundledSkills` or `CLAUDE_CODE_DISABLE_BUNDLED_SKILLS` turns them off, and two variables turn off the two named bundled skills. | chunk-w5hzhzjk.js: "disableBundledSkills:()=>M().optional().describe("Disable the skills and workflows that ship with Claude Code:"; chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_CLAUDE_API_SKILL:()=>De,CLAUDE_CODE_DISA" | in |
| **R43** | Skills from managed settings load unless `CLAUDE_CODE_DISABLE_POLICY_SKILLS` is set. | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_POLICY_SKILLS:()=>je,CLAUDE_CODE_DISABLE" | in |
| **R44** | The hidden `edit-skill-overrides` subcommand applies one skill state edit read as JSON for the editor extension; it serves an editor host (product-parity/D17, ADR 0076). | chunk-gj0z18zb.js: "s.command("edit-skill-overrides",{hidden:!0}).allowExcessArguments(!1).description("Apply one skill state edit" | deferred: server and web-app phase |
| **R45** | Custom commands from the user's, the project's and a plugin's `commands` folders are prompt commands named by their file and folder, with front matter for their description, hint, allowed tools and Model. | chunk-w5hzhzjk.js: "commands:()=>Ir().partial().shape.commands,agents:()=>Tr().partial().shape.agents,skills:()=>Dr().partial().sh"; research/register.md, the project skill and command in `-p` row of wave 7 | in |
| **R46** | `--plugin-dir` (and the hidden `--plugin-dir-no-mcp` and `CLAUDE_CODE_PLUGIN_DIRS`) loads a plugin folder, a folder of plugins or a `.zip` for one session as `<name>@inline`, and reports each invalid one in `system/init`'s plugin errors. | chunk-ht86dyvc.js: ".option("--plugin-dir <path>","Load a plugin from a directory or .zip for this session"; research/register.md, the `--plugin-dir` rows of waves 7 and 8 | in |
| **R47** | `--plugin-url` fetches a plugin `.zip` from a URL for one session. | chunk-ht86dyvc.js: ".option("--plugin-url <url>","Fetch a plugin .zip from a URL for this session only" | in |
| **R48** | A plugin's `plugin.json` manifest gives its `name`, `displayName`, `version`, `description`, `author`, `homepage`, `repository`, `license`, `keywords` and `metadata`, and an invalid manifest is refused with the recorded validation errors. | chunk-19h2agpx.js: "if(s==="plugin.json")h=ee(ns(_));else{let v=Ld(_,void 0,{untrusted:!0});h=v.notParsed?void 0:v.frontmatter}}ca"; chunk-w5hzhzjk.js: "name:()=>de().shape.name,displayName:()=>de().shape.displayName,version:()=>de().shape.version,description:()=" | in |
| **R49** | A plugin contributes its commands, agents, skills and hooks from its folders or the manifest's paths, and its tool servers unless the `CLAUDE_CODE_SKIP_PLUGIN_*` variables skip them. | chunk-apeq4vjx.js: "R$t(o,"hooks","hooks.json"),...s])}import{relative as ZOo,resolve as kTi}from"path";function zfd(e,o){let s=e."; chunk-gw03y702.js: "CLAUDE_CODE_SKIP_PLUGIN_MCP_SERVERS:()=>GD,CLAUDE_CODE_SKIP_" | in |
| **R50** | A plugin contributes themes, language servers, monitors, channels, default settings and types through the manifest's `themes`, `lspServers`, `monitors`, `channels`, `settings` and `types`. | chunk-w5hzhzjk.js: "themes:()=>Xn().partial().shape.themes,workflows:()=>Mr().shape.workflows,channels:()=>jr().partial().shape.ch"; chunk-w5hzhzjk.js: "lspServers:ct([Ge().describe("Path to .lsp.json configuration file relative to plugin root")" | in |
| **R51** | A plugin's `userConfig` declares options that the user sets at install or with `plugin configure`, kept in `pluginConfigs`. | chunk-w5hzhzjk.js: "userConfig:Te(n().regex("; chunk-w5hzhzjk.js: "pluginConfigs:()=>Te(n(),u({mcpServers:Te(n(),Te(n(),ct([n(),T(),M(),P(n())]))).optional().describe("User conf"; chunk-vvyf5z0n.js: "command("configure <plugin>").description(UH.configure.description).option("--json","Output as JSON").option("" | in |
| **R52** | A plugin's `dependencies`, `optionalDependencies`, `engines`, `defaultEnabled`, `network` and `experimental` decide what it needs enabled, which versions it runs on and whether it starts enabled; `network` is shown by `plugin validate` and limits nothing. | chunk-w5hzhzjk.js: "dependencies:()=>de().shape.dependencies,optionalDependencies:()=>de().shape.optionalDependencies,metadata:()="; chunk-w5hzhzjk.js: "dependencies:P(iwr()).optional().describe(" | in |
| **R53** | A plugin's `binaries` are fetched into its `bin` folder at install, pinned by SHA-256. | chunk-w5hzhzjk.js: "binaries:ce().transform(vPo).describe("sha256-pinned files to fetch into bin/ at install time,"; chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_BINARY_ASSETS:()=>AO,CLAUDE_CODE_PLUGIN_D" | Withdrawn (2027-01-01: not-copied: vendor-hosted, ADR 0046) |
| **R54** | `enabledPlugins` in each settings scope decides which installed or inline plugins load, and the install records in `installed_plugins.json` are written as the reference writes them. | chunk-w5hzhzjk.js: "enabledPlugins:()=>Te(n(),Xi()).optional().describe('Enabled plugins using plugin-id@marketplace-id format. Ex"; chunk-3a1n8ybq.js: "["installed_plugins.json","known_marketplaces.json"].map((o)=>Y(q(sc(),o)).then((s)=>s.isSymbolicLink()" | in |
| **R55** | `plugin marketplace add` adds a directory marketplace whose `marketplace.json` passes the schema, records it in `known_marketplaces.json` and the settings' `extraKnownMarketplaces`, and refuses an invalid one with the recorded messages. | chunk-vvyf5z0n.js: "command("add <source>").description(UH.marketplaceAdd.description).addOption(r()).option("--sparse <paths...>""; chunk-apeq4vjx.js: "manifestPath:hXe(Dt,".claude-plugin","marketplace.json"),finalPath:e,oldCopy:{asidePath:Pt,whenStuck:async(mn)"; chunk-w5hzhzjk.js: "extraKnownMarketplaces:()=>fe(()=>s("extraKnownMarketplaces")).describe("Additional marketplaces to make avail" | in |
| **R56** | Marketplaces from GitHub, git, a URL, npm, a file or a zip, fetched with the git options and variables the reference reads (`--sparse`, the git timeout, HTTPS first, keeping a marketplace whose remote fails). | chunk-w5hzhzjk.js: "url:n().describe("Full git repository URL")"; chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_GIT_TIMEOUT_MS:()=>VN,CLAUDE_CODE_PLUGIN_" | in |
| **R57** | `plugin marketplace list`, `remove` and `update` list, remove and refresh marketplaces, and `FORCE_AUTOUPDATE_PLUGINS` updates plugins when automatic updates are off. | chunk-vvyf5z0n.js: "command("list").description(UH.marketplaceList.description).option("--json","Output as JSON").addOption(r()).a"; chunk-gw03y702.js: "FORCE_AUTOUPDATE_PLUGINS:()=>pA,FORCE_CODE_TERMINAL:()=>IA,F" | in |
| **R58** | `plugin install` installs a marketplace plugin at user, project or local scope into the plugin cache (whose folders the cache variables move), with the recorded version choice, cache names, refusals and lines. | chunk-vvyf5z0n.js: "command("install <plugin>").aliases(UH.install.aliases).description(UH.install.description).option("-s, --scop"; chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_CACHE_DIR:()=>EU,CLAUDE_CODE_PLUGIN_GIT_T" | in |
| **R59** | `plugin uninstall`, `prune` and `restore-set-aside` remove a plugin, remove unused ones and restore what an update set aside. | chunk-vvyf5z0n.js: "command("uninstall <plugin>").aliases(UH.uninstall.aliases).description(UH.uninstall.description).option("-s," | in |
| **R60** | `plugin enable` and `plugin disable` turn an installed plugin on or off at a scope. | chunk-vvyf5z0n.js: "command("enable <plugin>").description(UH.enable.description).option("-s, --scope <scope>"," | in |
| **R61** | `plugin update` updates an installed plugin to its marketplace's version. | chunk-vvyf5z0n.js: "command("update <plugin>").description(UH.update.description).option("-s, --scope <scope>"," | in |
| **R62** | `plugin` (alias `plugins`) prints its help, and `plugin list` and `plugin details` list the installed plugins and show one. | chunk-vvyf5z0n.js: "command("plugin").alias("plugins").description("Manage Claude Code plugins").configureHelp(z_e());n.hook("preA"; chunk-vvyf5z0n.js: "command("list").description(UH.list.description).option("--json","Output as JSON").option("--available","Inclu" | in |
| **R63** | `plugin validate` checks a plugin or marketplace folder and reports errors and warnings, as JSON with `--json`. | chunk-vvyf5z0n.js: "command("validate <path>").description(UH.validate.description).option("--strict","Treat warnings as errors (e" | in |
| **R64** | `plugin init` scaffolds a plugin and `plugin tag` tags a release of it. | chunk-vvyf5z0n.js: "command("init <name>").aliases(UH.init.aliases).description(UH.init.description).option("--description <text>"" | in |
| **R65** | `plugin eval`, `plugin eval init` and the hidden `plugin test` run and scaffold a plugin's evaluation cases. | chunk-vvyf5z0n.js: "command("eval [target]").description(UH.eval.description).option("--case <glob>","Filter cases by name glob")." | in |
| **R66** | `/plugin` (aliases `/plugins`, `/marketplace`) opens the plugin panel with its Discover, Installed, Marketplaces and Errors views and the install, enable, disable and remove flows. | chunk-apeq4vjx.js: "type:"local-jsx",name:"plugin",aliases:["plugins","marketplace"],description:"Manage Claude Code plugins",imme"; research/register.md, the `/plugin` panel rows of waves 7 and 8 | in |
| **R67** | `/reload-plugins` activates pending plugin changes in the running session, and the plugin-folder watch and background refresh pick changes up as the two variables allow. | chunk-apeq4vjx.js: "type:"local",name:"reload-plugins",description:"Activate pending plugin changes in the current session",argume"; chunk-gw03y702.js: "CLAUDE_CODE_PLUGIN_DIR_WATCH:()=>PA,CLAUDE_CODE_PLUGIN_KEEP_" | in |
| **R68** | Managed settings restrict plugins: `strictKnownMarketplaces` (alias `allowedMarketplaces`), `blockedMarketplaces`, `disableCommandPluginSources`, `disableSideloadFlags`, `appendPlugins`, `prependPlugins` and `pluginTrustMessage`. | chunk-w5hzhzjk.js: "strictKnownMarketplaces:()=>fe(()=>P(qt())).describe('Enterprise strict list of allowed marketplace sources. W" | in |
| **R69** | The vendor's official marketplace, installed automatically, and the vendor's plugin suggestions. | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL:()=>he,"; chunk-w5hzhzjk.js: "pluginSuggestionMarketplaces:()=>P(n()).optional().describe("Marketplace names whose plugins may surface as co" | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0046) |
| **R70** | Plugins and skills synced from the vendor's web account by the `CLAUDE_CODE_SYNC_*` variables, the claude.ai marketplace, and the plugins and hooks forwarded to cloud sessions; they wait for Ryuzi's own hosted services (product-parity/D19, ADR 0076). | chunk-gw03y702.js: "CLAUDE_CODE_SYNC_PLUGINS:()=>vD,CLAUDE_CODE_SYNC_PLUGIN_INST"; chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_PLUGIN_FORWARDING:()=>JR,CLAUDE_CODE_DIS"; chunk-vvyf5z0n.js: ".option("--claudeai","Add the marketplace of this name that claude.ai hosts for you, by" | deferred: server and web-app phase |
| **R71** | The plugin and skill settings that a desktop or cowork host passes in (`--cowork`, the cowork and host variables, attribution and trust hand-offs); they serve a host (product-parity/D17, ADR 0076). | chunk-gw03y702.js: "CLAUDE_CODE_USE_COWORK_PLUGINS:()=>kD,CLAUDE_CODE_USE_NATIVE" | deferred: server and web-app phase |
| **R72** | `/output-style` lists the output styles or switches to one, `outputStyle` keeps the choice, and the built-in styles, the custom style files and a plugin's `outputStyles` change the system prompt as `keep-coding-instructions` and `force-for-plugin` say. | chunk-apeq4vjx.js: "type:"local",name:"output-style",supportsNonInteractive:!0,thinClientDispatch:"post-text",description:"List ou"; chunk-w5hzhzjk.js: "outputStyle:()=>n().optional().describe("Controls the output style for assistant responses"),viewMode:()=>B([""; chunk-apeq4vjx.js: "le=rze(_["keep-coding-instructions"]);if(_["force-for-plugin"]!==void 0)t(" | in |
| **R73** | Agent files in the user's and the project's `agents` folders and a plugin's `agents` register as agent types (a plugin's as `<plugin>:<agent>`), with their front matter keys read and checked as the reference reads them. | chunk-w5hzhzjk.js: "agents:()=>Tr().partial().shape.agents,skills:()=>Dr().partial().shape.skills,outputStyles:()=>Zn().partial()."; chunk-pahkf1dq.js: "Agent identifier. Required" | in |
| **R74** | `CLAUDE_CODE_HOOKS_SAME_THREAD` chooses where function hooks run inside the process, with no effect a user or a script can see. | chunk-gw03y702.js: "CLAUDE_CODE_HOOKS_SAME_THREAD:()=>lA,CLAUDE_CODE_HOST_ARTIFA" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R75** | `--bare` (and `CLAUDE_CODE_SIMPLE`) starts a minimal mode that skips the hooks of settings and installed plugins, LSP, plugin sync and the other parts its help lists. | chunk-ht86dyvc.js: ".option("--bare","Minimal mode: skip hooks (those defined in settings and by installed plugins;" | in |
| **R76** | The hidden `code-review` subcommand tests the code review on a repository: `code-review eval` sets up the cases, reviews them and scores the comments, shows and labels them, exports them and finds reverts in the history. | chunk-bpn1k3jq.js: ".command("code-review",{hidden:!0}).description("Test code review on a repo").configureHelp(z_e()).com" | in |

Acceptance examples:

- R5: Given a user PreToolUse hook on matcher `Bash` that prints `{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny"}}`, when a print run asks for a Bash call, then the call does not run and the reason reaches the next request, as `tests/fixtures/extensions/pretooluse-hook-bounds-and-json-print.json` records.
- R11: Given a Stop hook that exits 2 with stderr `STOP_ETA` once and then exits 0, when a print run ends a reply, then a second request carries the block text and the second Stop run has `stop_hook_active` true, as `tests/fixtures/extensions/stop-hook-print.json` records.
- R33: Given a project skill `probe-skill`, when the Model calls `Skill` with `skill` `probe-skill`, then the result is `Launching skill: probe-skill` and the next request carries the skill's body, as `tests/fixtures/extensions/skill-tool-print.json` records.
- R46: Given a `--plugin-dir` folder with a valid manifest, when a print run starts with `--output-format stream-json --verbose`, then `system/init` lists the plugin first as `<name>@inline`, as `tests/fixtures/extensions/plugin-dir-print.json` records.
- R55: Given a marketplace folder whose `marketplace.json` names an owner and one plugin, when `plugin marketplace add ./market` runs, then the user settings gain `extraKnownMarketplaces` and the command prints the recorded success line.

Notes on the rows:

- The hook events own their own behaviour (R5 to R23). Where an event belongs to a feature of another family, that family's row says when the feature happens: compaction (F07), permission prompts and auto mode (F08), Model switches (F04), tool server elicitation (F11), and teammates, tasks and worktrees (F12).
- R1 owns where hooks are declared. How the sources combine is `f09/R3`, the trust gate for a workspace's own hooks is `f09/R38`, and the records `--include-hook-events` adds are `f01/R26`.
- R49 owns the contribution. The tool servers a plugin starts and their connection are F11's; the agent types a plugin adds run as F12's sub-agents.
- R73 owns the agent file as a contribution: its discovery, its name, its front matter keys and its errors. What an agent type does when the Agent tool runs it (Model, tools, isolation, background) is F12's, and `/agents` is F12's.
- The hook events of sub-agents (SubagentStart and SubagentStop, R12) are F10's, like every hook event.
- The aliases `/plugins` and `/marketplace` are F03's `other` items, as F03 lists the aliases of the built-in commands. The `plugin:` keybinding actions of the panel are F02's.
- `--bare`, which turns hooks, plugins and skills off with other customizations, is a root option and belongs to F01 under the run's rule; R1, R32 and R46 cite it from there.

## Current state

The survey of 2026-12-17 traced 78 capabilities over F10 and F12 (notes in the run's research folder of the main checkout, `ref-f10-f12.md` and its detail file). For F10:

- Print mode runs command hooks of six events (SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PostToolUseFailure, Stop) from the user, project and local files and from plugins, with the matcher rules, the JSON decisions and the timeouts the fixtures record; the interactive shell runs none.
- SubagentStop, SessionEnd, Notification and PreCompact have fixtures and no code; the other 25 events, the four other hook types and the command keys beyond `command`, `args` and `timeout` have neither.
- Skills from the user, the project and plugins, the Skill tool, `/skills`, `/reload-skills` and live discovery are built and pinned by tests; the front matter keys beyond the first seven, `context: fork` and inline shell are not.
- `--plugin-dir`, `enabledPlugins`, `plugin marketplace add` and `plugin install` from a directory marketplace are built and pinned by `apps/cli/tests/plugins.rs`; the other `plugin` forms answer `unsupported invocation`, and the `/plugin` panel is built for its offline and local cases.
- `/output-style` is a row of the command table only.
- The verbatim register part of this family is [research/register.md](research/register.md), and its part of the interaction contract is [research/interaction-contract.md](research/interaction-contract.md).

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- Ryuzi keeps the reference's hook, plugin and skill vocabulary under its own names (ADR 0046): `.ryuzi-plugin/` for the plugin folder, `RYUZI=1` and `RYUZI_ENTRYPOINT` for the hook environment, and the profile's own plugin cache.
- In print mode an untrusted workspace's hooks and the plugins its files enable run nothing (ADR 0052, owned by `f09/R38`).

## Approaches considered

1. **One row per observable capability, with the hook events grouped by the feature that fires them (chosen).** Each event group can be measured, delivered and ticketed as one piece, and the surface list still names every event, key and option.
2. One row per hook event and per `plugin` subcommand option. Rejected: about 140 rows that differ only in a name, and tickets that cut one hook runner or one option parser many ways.
3. The plugin manifest members in F09 with the other schema members. Rejected: they are members of the plugin manifest schema that the same file holds, and their behaviour is the plugin's (product-parity, "Ownership in practice").

## Design

### Ownership in this family

- F10's setting keys are the keys whose behaviour is a hook, a skill, a plugin, a marketplace or an output style, and the members of the plugin manifest schema that sits in the settings schema file, except `mcpServers` (F11) and `workflows` (F12) (D1).
- A managed allowlist or denylist of plugins or marketplaces is F10's, as F09's D3 reads the root rule; the key that locks every customization to plugins, `strictPluginOnlyCustomization`, and `allowManagedHooksOnly` are F09's (D2).
- F10's root options are `--plugin-dir`, `--plugin-dir-no-mcp` and `--plugin-url`. `--disable-slash-commands` is F03's, `--include-hook-events` is F01's and `--bare` is F01's under the run's rule (D3).
- Every subcommand under `plugin`, with its options written `plugin <path> <flag>`, is F10's, and so are the hidden editor subcommands `edit-hook` and `edit-skill-overrides`. `agents --plugin-dir` is F12's, and the hidden `worktree-hook` and `remote-control-only-plugins` are left to F12 and F14 (D4).
- F10's slash commands are `/hooks`, `/skills`, `/reload-skills`, `/skill-doctor`, `/plugin`, `/reload-plugins` and `/output-style`. `/agents` is F12's and `/cloud-plugins` is F14's (D5).
- F10's tool is the Skill tool. The tools that search, suggest or publish skills and plugins of the vendor's web account (`SearchSkills`, `ListSkills`, `SuggestSkills`, `SearchPlugins`, `SuggestPluginInstall`, `PublishPlugin`, `propose_skills`) are F14's, as the run's rule gives the tools of the vendor's hosted services to F14 (D6).
- F10's environment variables are the names of the two env-var searches that hold `HOOK`, `PLUGIN`, `SKILL` or `MARKETPLACE`, read one by one, less the names another family's behaviour owns: the cloud-session `CLAUDE_CODE_CCR_*` names are F14's and the `CLAUDE_CODE_DESKTOP_*` names F13's (D7).
- Items that only the vendor's web account, its cloud sessions or a cowork host use are deferred to the server and web-app phase (R70, R71), and the official marketplace is withdrawn as vendor-hosted under ADR 0046 (R69). The web account's sync switches (`syncClaudeAiPlugins`, `syncClaudeAiSkills`) are F14's, the managed `allowedChannelPlugins` and `disableDirectMcpSkills` are F11's, and the desktop host's plugin and skill variables are F13's (D8, D12).

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F10 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- Discovering a hook, a skill, a command, a plugin or an agent file runs nothing: a manifest or front matter is read as data, and an invalid one is reported, never half-loaded.
- A hook that times out, fails or prints invalid JSON is contained: the turn goes on with the recorded notice, and only a typed decision of the event that allows one changes an Action (ADR 0046).
- A disabled, removed or reloaded contribution cannot still run: a selected entry whose plugin was disabled is refused, and a reload publishes a new set of names.
- A `plugin` form that Ryuzi parses but does not implement answers `ryuzi: unsupported invocation` with exit 1 until its row is delivered. The reference runs it; the ledger row states the gap.
- A fixture that records a case no Ryuzi test compares leaves its row `partial` or `measured`, with the fixture named in the gap.

## Testing decisions

- The seams are AS1 (print runs with pipes and a fresh profile: hook stdin and logs, requests, `system/init`, stdout and stderr, exit status and the plugin records) and AS2 on conhost (`/hooks`, `/skills`, `/plugin`, the slash menu and interactive hook notices), as the root spec defines them.
- Contributions are compared at AS5 with versioned plugin, skill and hook folders in a temporary profile and workspace, against the fixtures under `tests/fixtures/extensions/`.
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 34 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 34.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | F10's setting keys are the hook, skill, plugin, marketplace and output style keys, and the members of the plugin manifest schema in the settings schema file except `mcpServers` (F11) and `workflows` (F12) | this reading; the manifest members left out of every family | this reading | agent's call |
| D2 | A managed allowlist or denylist of plugins or marketplaces is F10's; `strictPluginOnlyCustomization` and `allowManagedHooksOnly` stay F09's, as F09's spec lists them | this split; every managed plugin key in F09 | this split | agent's call |
| D3 | F10's root options are `--plugin-dir`, `--plugin-dir-no-mcp` and `--plugin-url`; `--bare` is left to F01 under the run's rule, though F09's spec D4 named F10 | F01; F10 | F01 | agent's call |
| D4 | Every `plugin` subcommand and its options are F10's, and the hidden editor subcommands `edit-hook` and `edit-skill-overrides` are F10's and deferred under product-parity/D17 | F10; F13 | F10 | agent's call |
| D5 | `/agents` is F12's (agent types) and `/cloud-plugins` is F14's (cloud sessions); F10 keeps the other seven commands of its subject | F10; F12 and F14 | F12 and F14 | orchestrator's ruling of 2026-12-18 |
| D6 | The tools of the vendor's skill and plugin catalog and `propose_skills`, which needs the web account's skill sync, are F14's; F10 keeps the Skill tool only | F14; F10 | F14 | agent's call |
| D7 | F10's environment variables are the names holding `HOOK`, `PLUGIN`, `SKILL` or `MARKETPLACE`, read one by one; `CLAUDE_CODE_RESUME_SESSIONSTART_HOOKS_WAIT_MS` is F06's, `CLAUDE_CODE_SKILL_PROPOSALS` follows `propose_skills` to F14, and `CLAUDE_CODE_COORDINATOR_SKILL_GUIDANCE` and `DISABLE_BRIEF_MODE_STOP_HOOK` are left to F12 and F08, the three `CLAUDE_CODE_CCR_*` names to F14 and the three `CLAUDE_CODE_DESKTOP_*` names to F13 | this filter; every name in the registry read | this filter | agent's call |
| D8 | The web account's plugin and skill sync, cloud-session forwarding and the claude.ai marketplace are deferred under product-parity/D19; host hand-offs under D17; the official marketplace and the vendor's plugin suggestions are withdrawn as vendor-hosted under ADR 0046 | deferred and withdrawn as listed; all withdrawn | as listed | agent's call |
| D9 | The hook events are grouped by the feature that fires them, 19 rows for 35 events | grouped; one row per event | grouped | agent's call |
| D10 | Agent files and their front matter keys belong to F10 as contributions (discovery, naming, keys, errors), and so do the hook events of sub-agents; what an agent type does once it runs is F12's | split; all in F12 | split | orchestrator's ruling of 2026-12-18 |
| D11 | The `--cowork` option of fifteen `plugin` subcommands is one host item each, deferred with R71 | deferred; withdrawn | deferred | agent's call |
| D12 | Items listed by F10 and another family go to the other family: the `CLAUDE_CODE_CCR_*` sync names, `syncClaudeAiPlugins`, `syncClaudeAiSkills` and `/cloud-plugins` to F14, the `CLAUDE_CODE_DESKTOP_*` plugin and skill names to F13, `allowedChannelPlugins` and `disableDirectMcpSkills` to F11, and `/agents` to F12 | F10; the other family | the other family | orchestrator's ruling of 2026-12-18 |
| D13 | The `binaries` of a plugin (R53) are withdrawn as vendor-hosted under ADR 0046: the reference fetches them only for a plugin that comes from one of the vendor's own marketplaces, which Ryuzi does not use | withdrawn; fetch them for every marketplace, which the reference does not do | withdrawn | agent's call |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 34).

## Out of scope

- The trust gate for a workspace's hooks and plugins: `f09/R38`.
- The records that report hook events and the plugin install record: `f01/R26` and F01's records.
- The tool servers a plugin declares and their connection: F11.
- What an agent type does once the Agent tool runs it: F12.
- The vendor's skill and plugin catalog tools and its web account: F14.

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md); contract part: [research/interaction-contract.md](research/interaction-contract.md)
- ADRs: [0046](../../adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md), [0052](../../adr/0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md), [0066](../../adr/0066-run-agent-files-as-agent-types-in-print-mode.md), [0067](../../adr/0067-match-tool-hooks-by-the-comparators-matcher-rules.md), [0068](../../adr/0068-run-stop-command-hooks-after-the-last-reply-of-a-print-turn.md)
