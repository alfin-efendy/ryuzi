---
title: "F12 background and delegated work: sub-agents, background tasks, background Sessions, teams, workflows, worktrees and scheduling"
spec_id: f12-background-and-delegated-work
status: in-progress
size: standard
created: 2026-12-18
approved: "2026-12-29 by alfin-efendy (delegated to the orchestrator: R1, R10, R12, R14 to R16, R18, R30, R46, R51, R55, R61, R62, R66 and R71 say what was recorded, ruled and built; R10, R30, R39, R40, R56, R59 and R66 name the ADRs they deviate by; the current state is short; D14 and D24 carry a note, 2026-12-29)"
approved_digest: "sha256:b8ac4b885c1ea083023921e23bf0ce80c56511de410ec8c61d064237d08fb85f"
language: id
published: []
tickets: docs/specs/2026-12-18-f12-background-and-delegated-work/tickets/
tracker: ""
tracker_epic: ""
---

# F12 background and delegated work: sub-agents, background tasks, background Sessions, teams, workflows, worktrees and scheduling

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F12: sub-agents and agent types, background tasks and their tools, background Sessions and their commands, teams and workflows, worktrees, and the scheduling tools. Each capability is one requirement row with its reference evidence and its scope. The state of each row and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As a user, I can delegate within scope, leave acknowledged work running and return to it." Its distinguishing observation: "Detach, close the client, reach an approval, reattach after a cursor, then deny or stop. One writer, no duplicate Task, no unattended effect. Clean up only owned resources."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic".

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids of the verbatim register part.

## Goals, non-goals, anti-goals

- Goal: every F12 item the extraction method of the root spec returns is owned by one row here.
- Goal: a user can tell from the ledger which delegation, background and worktree behaviours Ryuzi matches today.
- Non-goal: closing a gap or measuring the reference again. Rows without a measurement stay `unmeasured`.
- Non-goal: the record shapes that background and delegated work writes (`task_started`, `task_notification` and the others). F01 owns them (f01/R32), and the rows here cite them.
- Anti-goal: a detached Action that runs without a decision. A background Session that needs approval waits, as the root spec's "Detached work: owner and observers" rule says.

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | The Agent tool is offered with its recorded description and input schema: `description`, `prompt`, `subagent_type`, `model`, `effort`, `run_in_background` and `isolation`, and with teams on also `name`, `team_name` and `mode`, of which the last two have no effect. A call may carry `cwd`, which is not offered and leaves the sub-agent in the Workspace. | chunk-g998fret.js: "name:yt,searchHint:"delegate work to a subagent""; research/register.md, "Agent tool offer in print mode" | in |
| **R2** | A foreground sub-agent (`run_in_background` false) runs its own requests with its own tools, and its final reply returns to the calling conversation as one hand-back tool result. | chunk-7pst6nva.js: "Subagent hand-back enforcement failed"; research/register.md, "Sub-agent with run_in_background omitted and false" | in |
| **R3** | A sub-agent launched without `run_in_background` false runs in the background: the call returns `Async agent launched successfully.` at once, a task notification brings its result to a later request, and the result counts it under `started_in_background`. | chunk-g998fret.js: "run_in_background:M().optional().describe("Agents run in the background by default;" | in |
| **R4** | On the interactive screen a background Agent call shows `Backgrounded agent (↓ to manage · ctrl+o to expand)`, the waiting line for unfinished agents and a completion row per agent. | chunk-d6s07s7y.js: ""Fetching in background":"Backgrounded agent""; research/register.md, "Background sub-agent and the Sessions view" | in |
| **R5** | Several Agent calls in one reply launch together under one grouped row (`2 background agents launched (↓ to manage)`), and their completions reach the next request in order. | chunk-d6s07s7y.js: "" background agents launched""; research/register.md, "Two Agent calls in one reply" | in |
| **R6** | A sub-agent may launch a nested sub-agent up to the spawn depth limit (`CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH`); only the outer call shows in the main transcript, and the nested metadata records `parentAgentId` and `spawnDepth`. | chunk-gw03y702.js: "CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH:()=>WN"; research/register.md, "Nested sub-agent launched by an outer agent" | in |
| **R7** | Escape during a held sub-agent run interrupts the main request with the interruption marker, and the first Ctrl+C while background agents run stops them with `Background agents stopped`. | chunk-d6s07s7y.js: "text:"Background agents stopped""; research/register.md, "Escape during held sub-agent runs" | in |
| **R8** | Down selects the main conversation and then each background agent; Enter on an agent opens its view with its prompt, the replies and tool calls it has made so far, its end, and a `Message @<type>…` composer, and Up, Left and Escape return as recorded. | chunk-7efwbsvy.js: "Message @"; research/register.md, "Down and Enter between main and sub-agent views" | in |
| **R9** | Ctrl+O expands a background Agent call to its prompt and Model and a second Ctrl+O collapses it again. | chunk-d6s07s7y.js: "ctrl+o to expand"; research/register.md, "Ctrl+O expands and collapses a background call" | in |
| **R10** | The built-in agent types `general-purpose`, `Explore`, `Plan` and `statusline-setup` are offered and listed in the environment. The reference's types `claude` and `claude-code-guide`, which describe another product, are not. `CLAUDE_CODE_DISABLE_EXPLORE_PLAN_AGENTS` removes Explore and Plan, and `CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS` removes every built-in type in a non-interactive Session. | chunk-apeq4vjx.js: "agentType:"Explore""; research/register.md, "Agent tool offer in print mode" | in; Deviates: ADR 0066 |
| **R11** | `subagent_type: "fork"` starts a sub-agent that inherits the conversation and the parent's Model and effort, switched by `CLAUDE_CODE_FORK_SUBAGENT`. | chunk-g998fret.js: "Ignored for subagent_type: "fork" \u2014 forks always inherit the parent model." | in |
| **R12** | A sub-agent's Model and effort come from the call's `model` and `effort`, the agent definition, or the sub-agent variables (`CLAUDE_CODE_SUBAGENT_MODEL`, `CLAUDE_CODE_SUBAGENT_MODEL_FORCE`, `CLAUDE_CODE_SUBAGENT_NO_SMALL_MODELS`, `CLAUDE_CODE_SUBAGENT_EFFORT`), in the recorded order. | chunk-g998fret.js: "Optional model override for this agent." | in; Deviates: ADR 0096, ADR 0097, ADR 0099, ADR 0100 |
| **R13** | A file agent type is offered to the Agent tool with its name, description and tools, and its sub-agent gets only the tools its `tools` and `disallowedTools` leave. | chunk-ct0ywn12.js: "disallowedTools:P(n()).optional().describe("Array of tool names to explicitly disallow for this agent."; research/register.md, "Agent files and types (ADR 0066)" | in; Deviates: ADR 0066 |
| **R14** | `--agents <json-or-file>` defines custom agent types for the Session from JSON or, in print mode, from a file. A definition's `permissionMode`, `skills`, `mcpServers`, `hooks`, `isolation` and `background` hold for a sub-agent of the type. The first four hold for a workflow's agent too, and all of the four but `permissionMode` for an observer. A teammate takes none of the four. | chunk-ht86dyvc.js: ".option("--agents <json-or-file>"" | in |
| **R15** | `--agent <agent>` and the `agent` setting run the main conversation as the named agent, with its system prompt, tool restrictions and Model. An appended system prompt follows the agent's. A replacing system prompt stands over the agent's in print mode, and in the interactive shell the agent's stands. | chunk-ht86dyvc.js: ".option("--agent <agent>","Agent for the current session" | in |
| **R16** | A sub-agent's tool calls are judged by the Session's permission rules and by its permission mode or the mode the agent type names (R14), in print mode and on the interactive screen. | chunk-g998fret.js: "Subagents inherit the parent session's permission mode;"; research/register.md, "Sub-agent Bash call with no permission rule" | in |
| **R17** | Eligible sub-agents deliver a final report through SubagentHandback only when the spawner and the child's derived permission mode are both auto. `CLAUDE_CODE_DISABLE_SUBAGENT_HANDBACK` disables the offer. This waits for auto permission mode (product-parity/D21). | chunk-hqqbswma.js: "e.mode==="auto"" and chunk-4zpg8dzx.js: "H3a(Wt)&&Xo(Wt).mode==="auto"" | deferred: server and web-app phase |
| **R18** | The ListAgents tool and `/list-agents` list the sub-agents, teammates and other Sessions a message can reach, with their state; `CLAUDE_CODE_DISABLE_SUBAGENT_NAMES` does not change what they list. | chunk-k56wtb0k.js: "searchHint:"list agents you can SendMessage to""; research/register.md, "ListAgents and SendMessage after a tool search" | in |
| **R19** | SendMessage reaches a named sub-agent, teammate or the main conversation. A running sub-agent takes the message at its next tool round. If it finishes first or has already completed, it resumes with the message and notifies again. Unreachable or malformed recipients get the recorded result. | chunk-nkgzbsyw.js: "case"agent-live"", "case"agent-stopped"" | in |
| **R20** | Sessions on the same machine exchange messages (SendMessage to another Session, `notify_when_idle`), and `crossSessionInbound` accepts, holds or refuses inbound messages. | chunk-nkgzbsyw.js: "notify_when_idle:q0(M().optional()).describe("Ask a session ON THIS MACHINE" | in |
| **R21** | Messages to Sessions on another machine or in the cloud, through Remote Control (`isolatePeerMachines`, the SendMessage `options`); they wait for Ryuzi's own hosts (product-parity/D17, product-parity/D19). | chunk-w5hzhzjk.js: "Require explicit approval before SendMessage can reach a peer session on another machine via Remote" | deferred: server and web-app phase |
| **R22** | Background sub-agents report progress summaries, switched by `CLAUDE_CODE_AGENT_PROGRESS_SUMMARIES` and `CLAUDE_CODE_DISABLE_AGENT_PROGRESS_SUMMARIES`. | chunk-gw03y702.js: "CLAUDE_CODE_AGENT_PROGRESS_SUMMARIES:()=>cR" | in |
| **R23** | At most `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS` sub-agents run at once (20 by default), and a background sub-agent that stalls beyond `CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS` is ended as recorded. | chunk-gw03y702.js: "CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS:()=>KN" | in |
| **R24** | `CLAUDE_CODE_SUBAGENT_CONFIG_WARNING` and `CLAUDE_CODE_SUBAGENT_HISTORY` change the warning about a sub-agent's configuration and the history a sub-agent receives. | chunk-gw03y702.js: "CLAUDE_CODE_SUBAGENT_CONFIG_WARNING:()=>Un" | in |
| **R25** | `/subtask <task>` sends a sub-agent off with the full context, and its result comes back to the conversation. | chunk-apeq4vjx.js: "type:"local-jsx",name:"subtask",description:"Send a subagent off with your full context" | in |
| **R26** | `/agents` prints the notice that the command was removed and returns to the composer, with no request. | chunk-apeq4vjx.js: "type:"local",name:"agents",description:"(removed) Ask Claude to create/manage subagents"; research/register.md, "`/agents` with a project agent" | in |
| **R27** | A background command gets a task id and an output file, its output file ends with `[exited with code <n>]`, and its end reaches the model as a task notification, inside the running Turn or in a new Turn. | chunk-kcay3hjs.js: "[exited with code ${N}]"; research/register.md, "Background Bash command returns task ID, print mode" | in |
| **R28** | A background task's output file is read with the Read tool, while it runs and after it ended. | chunk-w5hzhzjk.js: "Read a background task's output file with the Read tool instead."; research/register.md, "Print-mode Read of a background command's output" | in |
| **R29** | The TaskStop tool (aliases KillShell and KillBash) stops a running background task by `task_id` or by the deprecated `shell_id`, and refuses an unknown, ended or missing id with the recorded errors. | chunk-706v46py.js: "name:pa,searchHint:"kill a running background task""; research/register.md, the TaskStop rows | in |
| **R30** | The Monitor tool runs a command or a WebSocket watch in the background, delivers each output line as a task notification, and ends at `timeout_ms` at the latest. The tool offers no `persistent` member. | chunk-pttehbb1.js: "searchHint:"watch, monitor, or keep an eye on a process/log/command"; research/register.md, "Monitor streams events as task notifications, print mode" | in; Deviates: ADR 0070, ADR 0092 |
| **R31** | The interactive footer counts background shells (`1 shell · ↓ to manage`); Down and Enter open the list and a shell's detail with its runtime and last lines, `x` stops the shell, and the exit dialog names the shells still running. | chunk-rn5fv340.js: "S?"No output yet":"No output""; research/register.md, the background shell rows | in |
| **R32** | `/tasks` (alias `/bashes`) opens the background work of the Session, shells and sub-agents, as a detail for one running item or as the `Background` list. | chunk-apeq4vjx.js: "type:"local-jsx",name:"tasks",aliases:["bashes"],description:"View and manage this session's background work""; research/register.md, "`/tasks` with one running sub-agent and after completion" | in |
| **R33** | Print mode waits for background work after the last Turn and delivers completion notifications. A positive `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS` bounds the wait for a Monitor. Zero disables that ceiling. A background Bash command runs to completion unless its own deadline intervenes. | chunk-gw03y702.js: "CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS:()=>Oa" | in |
| **R34** | The background task switches (`CLAUDE_CODE_DISABLE_BACKGROUND_TASKS`, `CLAUDE_AUTO_BACKGROUND_TASKS`, `CLAUDE_CODE_BG_TASKS_REPORT_RUNNING`, `CLAUDE_CODE_DISABLE_QUIET_BACKGROUND_WAIT`, `CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP`, `CLAUDE_CODE_DISABLE_BG_EXIT_HANDOFF`) change whether and how work moves to the background, as recorded. | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_BACKGROUND_TASKS:()=>Jr" | in |
| **R35** | The Yield tool waits for the Session's background work and the Poll tool returns queued harness events, with the Poll variables (`CLAUDE_CODE_POLL_EVENTS`, `CLAUDE_CODE_POLL_EVENT_DECLARATIONS`, `CLAUDE_CODE_QUEUED_NOTIFICATIONS_BY_POLL`). | chunk-4qvr4kvv.js: "searchHint:"wait for your background work"" | in |
| **R36** | A tool server's long call moves to the background as an MCP task, which McpTaskCheck, McpTaskShowQuestion and McpTaskResumePolling follow, switched by `CLAUDE_CODE_DISABLE_MCP_TASKS`, `CLAUDE_CODE_DISABLE_MCP_TASK_BACKGROUND` and `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS`. | chunk-gdzqt2f5.js: "name:w1t,searchHint:"get the status of a background MCP task"" | in |
| **R37** | The task list tools TaskCreate, TaskGet, TaskList and TaskUpdate keep a task list per Session in the profile, offered by Model and switched by `CLAUDE_CODE_ENABLE_TASKS`; `CLAUDE_CODE_TASK_LIST_ID` shares a list. | chunk-706v46py.js: "searchHint:"create a task in the task list""; research/register.md (ADR 0059) | in; Deviates: ADR 0059 |
| **R38** | The GetTask tool, which this build registers with `isEnabled(){return!1}`, so that no Model or script can call it. | chunk-2zd4kac9.js: "var Kb="GetTask",SSd=". GetTask is not a tool you can call." | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D46) |
| **R39** | `--bg "<prompt>"` starts the Session in the background and prints `backgrounded · <short id>` and the four hint lines, exit 0, before the first request; `--bg -p` conflicts, an untrusted Workspace is refused, and `--bg` without a prompt starts an idle Session. | chunk-ht86dyvc.js: "new wi("--bg, --background","Start the session in the background"; research/register.md, "`--bg` launch" | in; Deviates: ADR 0025, ADR 0089 |
| **R40** | The first launch starts a service that owns background Sessions, keeps a profile lock and log, restarts crashed workers and exits after the last Session settles. `CLAUDE_CODE_DAEMON_COLD_START` overrides `daemonColdStart`. The default is transient. The ask value offers persistent installation. | chunk-5kmbjrwz.js: "function Psi(){let e=process.env.CLAUDE_CODE_DAEMON_COLD_START" | in; Deviates: ADR 0089 |
| **R41** | `agents` on a pipe refuses with a pointer to `--json`; `agents --json` prints the active Sessions as a JSON array with their state, `--all` adds the stopped ones, and `--cwd` filters by directory. | chunk-sk23fbq3.js: ".command("agents").description("Manage background agents")"; research/register.md, "`agents`" | in |
| **R42** | `agents` on a terminal opens the agent view, which lists the Sessions and dispatches new ones with the settings, servers, permission mode, Model, effort and agent its options give. | chunk-sk23fbq3.js: ".option("--permission-mode <mode>","Default permission mode for sessions dispatched from agent view")" | in |
| **R43** | `logs <id or name>` replays a background Session's screen, and fails with its own message after `stop`, after the service exited and after `rm`. | chunk-sk23fbq3.js: "new ekt("logs").argument("<id"; research/register.md, "`logs`" | in |
| **R44** | `attach <id or name>` shows the Session's own screen at the client's size, passes keys through, detaches with Ctrl+Z while the Session keeps running, and wakes a stopped Session with its conversation and no request. | chunk-06334fgv.js: "Waking session ${i}"; research/register.md, "`attach`" | in |
| **R45** | `stop <id>` (alias `kill`) stops a background Session and keeps its conversation; an unknown id gives `No session matching '<id>'`, exit 1. | chunk-sk23fbq3.js: "new ekt("stop").alias("kill")"; research/register.md, "`stop` and `kill`" | in |
| **R46** | `rm <id>` removes the job and its owned worktree and branch but keeps the conversation. It refuses dirty worktrees by default. `--discard-unpushed` binds consent to a commit and worktree. `--force-remove-worktree` handles failed removal, and protects tracked changes: the branch goes where git carries the removal out, and stays where git cannot and the folder is deleted. | chunk-06334fgv.js: "no uncommitted changes to tracked files, submodules included" | in |
| **R47** | `--bg --resume <session-id> [prompt]` continues a conversation no process holds under its own id, and starts a copy with a note when the Session already runs in the background or the id is partial. | chunk-06334fgv.js: "is already running in the background, so this started a copy"; research/register.md, "`--bg --resume`" | in |
| **R48** | `respawn [id]` and `respawn --all` restart background Sessions so that they run the current version. | chunk-sk23fbq3.js: "new ekt("respawn").argument("[id]").option("--all","Restart every running background session")" | in |
| **R49** | `/background` (alias `/bg`) sends the current Session to the background and frees the terminal, with an optional prompt. | chunk-2r1tn8qs.js: "type:"local-jsx",name:"background",aliases:["bg"],description:"Send this session to the background" | in |
| **R50** | `/stop` in a background Session stops it and keeps its transcript and worktree. | chunk-t1ea5qt1.js: "type:"local-jsx",name:"stop",description:"Stop this background session; transcript and worktree are kept"" | in |
| **R51** | `/daemon`, which would manage the background service and its scheduled routines, is not offered: it is an unknown command, with and without a running service. | chunk-dq0qkezy.js: "type:"local-jsx",name:"daemon",description:"Manage background services and routines"" | in |
| **R52** | The `disableAgentView` setting and `CLAUDE_CODE_DISABLE_AGENT_VIEW` turn off the agent view, `--bg`, `/background` and the background service. | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_AGENT_VIEW:()=>yr"; research/register.md, "`--bg` launch" | in; Deviates: ADR 0004 |
| **R53** | A background Session started in tmux shows its tmux session and how to detach, from `CLAUDE_CODE_TMUX_SESSION`, `CLAUDE_CODE_TMUX_PREFIX` and `CLAUDE_CODE_TMUX_PREFIX_CONFLICTS`. | chunk-95501bc6.js: "tmux session:" | in |
| **R54** | By default or with `worktree.bgIsolation` set to `worktree`, a background Session cannot Edit or Write in the main checkout until it calls EnterWorktree. With `none` it can edit there directly. | chunk-w5hzhzjk.js: "blocks Edit/Write in the main checkout until EnterWorktree is called" | in |
| **R55** | A background launch sends the recorded title, state classification and label requests, whose label names the Session; `CLAUDE_CODE_BG_CLASSIFIER_MODEL` changes the Model of none of them. | chunk-06334fgv.js: "C=_No("cli-bg-dispatch")"; research/register.md, "`--bg` launch" | in; Deviates: ADR 0037 |
| **R56** | `-w, --worktree [name]` creates a git worktree on a new branch for the Session and runs there; a permission prompt in such a background Session waits for an attached client. | chunk-ht86dyvc.js: "o.option("-w, --worktree [name]","Create a git worktree for this session"; research/register.md, "`--bg -w` and a permission prompt" | in; Deviates: ADR 0087 |
| **R57** | `--tmux` creates a tmux session (or iTerm2 panes) for the worktree that `--worktree` made. | chunk-ht86dyvc.js: "o.option("--tmux","Create a tmux session for the worktree" | in |
| **R58** | The EnterWorktree tool creates a worktree or switches into an existing one, and ExitWorktree leaves it, keeping or removing it. | chunk-706v46py.js: "name:sU,searchHint:"exit a worktree session and return to the original directory"" | in |
| **R59** | The `worktree` settings choose the directories linked into a new worktree (`symlinkDirectories`), the sparse checkout (`sparsePaths`) and the ref a new worktree branches from (`baseRef`). | chunk-w5hzhzjk.js: "worktree:()=>u({symlinkDirectories:P(n()).optional()" | in; Deviates: ADR 0087 |
| **R60** | `worktree.location`, the folder where the desktop host creates the worktrees of SSH Sessions; it waits for Ryuzi's own desktop app (product-parity/D17). | chunk-w5hzhzjk.js: "location:n().optional().catch(void 0).describe("Directory under which Claude Code Desktop creates the worktrees" | deferred: server and web-app phase |
| **R61** | An Agent call with `isolation: "worktree"` runs the sub-agent in a temporary git worktree, kept when it changed something. | chunk-g998fret.js: "isolation:B(["worktree","remote"]).optional().describe('Isolation mode." | in; Deviates: ADR 0096 |
| **R62** | `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS` enables teammates in tmux, iTerm2 or in process according to `teammateMode` and `--teammate-mode`. In-process teammates idle between Turns and wake on messages, also after they were stopped or left. Escape in a teammate's view stops its Turn alone, and its long history is summarized. Only the interactive shell has a team: print mode runs a named call as a sub-agent, and `CLAUDE_CODE_TEAM_TEARDOWN_PARK_TIMEOUT_MS` changes nothing there. | chunk-jweyq8hm.js: "function RK(){return r.CLAUDE_CODE_TEAM_TEARDOWN_PARK_TIMEOUT_MS??1e4}" | in |
| **R63** | A teammate process is started with the hidden teammate options (`--agent-id`, `--agent-name`, `--team-name`, `--agent-color`, `--agent-type`, `--lead-verify-key`) and acts as that teammate; `--plan-mode-required` is F08's (f08/R28). | chunk-ht86dyvc.js: "new wi("--agent-id <id>","Teammate agent ID")" | in |
| **R64** | Observer agents, turned on by `CLAUDE_CODE_EXPERIMENTAL_OBSERVER_AGENTS`, watch the Session and its sub-agents. | chunk-gw03y702.js: "CLAUDE_CODE_EXPERIMENTAL_OBSERVER_AGENTS:()=>JC" | in |
| **R65** | Coordinator mode (`CLAUDE_CODE_COORDINATOR_MODE`) makes the main conversation hand work to workers, with the extra tools, skill guidance and Model inheritance its variables set. | chunk-pm44h3fg.js: "process.env.CLAUDE_CODE_COORDINATOR_MODE" | in |
| **R66** | The Workflow tool runs a workflow script or a named workflow (`.claude/workflows/`), with arguments, a persisted script path and a resume from an earlier run, under the concurrency, stagger and Model variables. | chunk-8d7sd4x9.js: "searchHint:"orchestrate subagents with deterministic JavaScript workflow" | in; Deviates: ADR 0088, ADR 0094, ADR 0097, ADR 0100 |
| **R67** | `enableWorkflows`, `disableWorkflows`, `CLAUDE_CODE_WORKFLOWS` and `CLAUDE_CODE_DISABLE_WORKFLOWS` turn the workflows feature on or off. | chunk-w5hzhzjk.js: "enableWorkflows:()=>M().optional().describe("Enable or disable the Workflows feature for this u" | in |
| **R68** | `workflowSizeGuideline` and the size warning variables set the size a written workflow aims for and when its size is warned about. | chunk-w5hzhzjk.js: "workflowSizeGuideline:()=>B(["unrestricted"" | in |
| **R69** | `skipWorkflowUsageWarning`, whose warning auto permission mode shows before a workflow; it waits for auto mode, the first item of the server and web-app phase (product-parity/D21). | chunk-w5hzhzjk.js: "skipWorkflowUsageWarning:()=>M().optional().describe("@internal Whether the user has accepted the multi-" | deferred: server and web-app phase |
| **R70** | The `ultracode` keyword in a prompt, switched by `workflowKeywordTriggerEnabled`, and the `ultracode` setting turn a Turn or the Session to workflow orchestration. | chunk-w5hzhzjk.js: "workflowKeywordTriggerEnabled:()=>M().optional().describe('Enabl" | in |
| **R71** | `/workflows` browses the running and completed workflows: the runs, a run's phases, a phase's agents, and an agent's task, Model, effort and conversation. Its keys stop, pause, resume and save a run, and stop, restart and filter the agents. | chunk-z1v0c16v.js: "type:"local-jsx",name:"workflows",aliases:[],description:"Browse running and completed workflows"" | in; Deviates: ADR 0098 |
| **R72** | Server-launched workflow Sessions (`/workflow-launch-exec`, `CLAUDE_WORKFLOW_NAME_ONLY`) include server-authored runs that hide the script, journal its digest and refuse an edited script on resume. They wait for Ryuzi’s server (product-parity/D5, product-parity/D19). `/__remote-workflow` belongs to F14. | chunk-6nwfvavx.js: "serverAuthoredCarrier:u=!1", "withholdScriptFromSdkEvents:u" and chunk-gwsjqgy4.js: "hiddenScriptSha256:Ve(g)" | deferred: server and web-app phase |
| **R73** | CronCreate schedules a recurring or one-shot prompt for the Session (durable on request), CronList lists the jobs and CronDelete cancels one; `CLAUDE_CODE_DISABLE_CRON` turns them off. | chunk-rz4hgjf2.js: "searchHint:"schedule a recurring or one-shot prompt"" | in |
| **R74** | ScheduleWakeup self-paces the dynamic `/loop`: it schedules the next tick, records a no-op tick, or stops the loop, under `CLAUDE_CODE_LOOP_KEEPALIVE` and `CLAUDE_CODE_LOOP_PERSISTENT`. | chunk-706v46py.js: "The /loop input to fire on wake-up." | in |
| **R75** | `--proactivity <level>`, `CLAUDE_CODE_PROACTIVE` and `CLAUDE_CODE_DISABLE_PROACTIVITY` set how much the Session acts on its own between prompts. | chunk-ht86dyvc.js: "new wi("--proactivity <level>",void 0)" | in |
| **R76** | The variables the reference passes between its own processes for background Sessions, teammates and relaunches (the `CLAUDE_BG_*` handoff names, `CLAUDE_JOB_DIR`, `CLAUDE_CODE_SESSION_KIND` and the others in the surface list), `--parent-session-id` (analytics only) and the `taskOutputMaxChars` setting (no effect). | chunk-ht86dyvc.js: "new wi("--parent-session-id <id>","Parent session ID for analytics correlation")" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R77** | The SendFile tool, which sends files to another Session on the same machine; this build enables it only under `S("tengu_send_file",!1)`, a feature flag that defaults off and that only the vendor's service can turn on. | chunk-9183rhzk.js: "function fKt(){return Yl()&&S("tengu_send_file",!1)}" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D46) |
| **R78** | `/batch` researches and plans a large change, then runs it in parallel background agents that each open a pull request. | chunk-q28p4etq.js: "name:"batch",menuDescription:"Plan a large change; background agents each open a PR",description:"Rese" | in |
| **R79** | With workflows and bundled skills enabled, the user runs `/deep-research <question>` by name. The command asks for Workflow with `name` set to `deep-research` and the question in `args`. The Model cannot invoke the command on its own by default. The workflow searches the web, checks claims and returns a cited report. | chunk-5zsab5k8.js: "disableModelInvocation:i,offeredToTenants:!0", "e="deep-research"" and chunk-g2z69syr.js: "kind:"workflow"" | in |
| **R80** | Each available named workflow contributes a slash command tagged `[dynamic workflow]`. Submitting it prompts the Model to call Workflow with that name and any trimmed argument. The command’s invocation settings govern Model selection. | chunk-g2z69syr.js: "kind:"workflow"", "getPromptForCommand", "disableModelInvocation" | in |

Acceptance examples:

- R3: Given print mode and a Model reply with one Agent call that omits `run_in_background`, when the run ends, then the call's result is `Async agent launched successfully.`, a later request carries the task notification with the sub-agent's result, and the result record counts the sub-agent under `started_in_background`, as `tests/fixtures/background/subagent-run-print.json` records.
- R29: Given a background command started by Bash and loaded TaskStop, when TaskStop is called with `task_id` set to the command's id, then the result is the recorded success JSON with `task_type` `local_bash`, and stdout writes `task_updated` with status `killed` before the TaskStop user record, as `tests/fixtures/background/bk-stop-print.json` records.
- R39: Given a trusted Workspace and a piped `--bg "<prompt>"`, when it runs, then stdout holds `backgrounded · <first 8 characters of the Session id>` and the four hint lines, and the exit status is 0 before the Turn's first request.
- R45: Given no background Session with id `deadbeef`, when `stop deadbeef` runs, then stderr holds `No session matching 'deadbeef'` and the exit status is 1.
- R46: Given a background Session started with `--bg -w` and a clean worktree with no unpushed changes, when `rm <id>` runs, then the Session leaves every list and its worktree and branch are deleted while its conversation is kept.

Notes on the rows:

- R1 and R3 own the Agent tool's offer and launch. The record shapes they write belong to F01 (f01/R27 for forwarded sub-agent text, f01/R32 for the task records), and the hook events `SubagentStart`, `SubagentStop`, `TaskCreated`, `TaskCompleted`, `TeammateIdle`, `WorktreeCreate` and `WorktreeRemove` belong to F10.
- R13 owns the offer of a file agent type and the narrowing of its tools. Reading agent files and their front matter is F10's subject ("agent files as contributions").
- R27 owns the background task: its id, its output file and its notification. The Bash and PowerShell input `run_in_background` and the Bash timeout belong to F08.
- R31 and R8 own what the background views show. Their keys are keybinding actions of F02 (`task:background`, `chat:killAgents`, the `agents:*` actions).
- R36 takes the tools of background MCP tasks, by the run notes' rule that the tools of background tasks are F12's. The MCP client itself belongs to F11.
- R61 includes the local fallback for `isolation: "remote"`. Cloud execution waits with R21 for the server and web-app phase. Workflow’s `agent()` refuses remote isolation in this build (R66).

## Current state

[ledger.md](ledger.md) holds the state of each row. In short:

- Print mode and the interactive shell offer the Agent tool and run sub-agents through one launcher, in the foreground and in the background (ADR 0091).
- Background commands, Monitor, the task list tools, ListAgents, SendMessage, the worktree tools, the workflows and the scheduling tools work in both.
- Teammates run in the process of the interactive shell (ADR 0093). There are no pane hosts for tmux and iTerm2.
- Background Sessions run on Windows under one transient service per profile (ADR 0089).
- The verbatim register part of this family is [research/register.md](research/register.md), and the interaction contract part is [research/interaction-contract.md](research/interaction-contract.md).

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- One writer per Session: a detach succeeds only after the background service owns the Session, and a second writer is refused (product-parity, "Detached work: owner and observers").

## Approaches considered

1. **One row per observable capability, with variables and settings grouped under the behaviour they change (chosen).** 99 environment variables share 30 rows, and the internal handoff variables share one withdrawn row. The surface list still names every item.
2. One row per environment variable. Rejected: rows that differ only in a name, and tickets that cut one behaviour many ways.
3. Leaving the background MCP task tools to F11. Rejected: the run notes give the tools of background tasks to F12, and F11's subjects name the MCP client and protocol, not the task tools.

## Design

### Ownership in this family

- F12's tools are the Agent tool, the background task tools (TaskStop, Monitor, Yield, Poll, the McpTask tools), the task list tools, the team and messaging tools (ListAgents, SendMessage, SubagentHandback, and SendFile, withdrawn under product-parity/D46), the Workflow tool, the worktree tools and the scheduling tools (CronCreate, CronDelete, CronList, ScheduleWakeup), with their input keys.
- F12's root options are those of sub-agents, background Sessions, teammates, worktrees and proactivity. F01 keeps `--forward-subagent-text`, F05 keeps `--task-budget`, F07 keeps `--append-subagent-system-prompt` and `--append-subagent-system-prompt-file`, and F08 keeps `--plan-mode-required` (f08/R28), which comes first in family order.
- The background Session subcommands (`agents`, `attach`, `logs`, `stop`, `respawn`, `rm`) and their options are F12's, written `<subcommand path> <flag>` (product-parity/D45).
- `/fork` belongs to F06, which names forking in its subjects and comes first in family order. The aliases `/bashes`, `/bg` and `/peers` are F03's `other` items.
- The record shapes are F01's (f01/R32), the hook events F10's, the keybinding actions F02's, and the control subtypes F11's.

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F12 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- A background Session that reaches a permission prompt waits; `agents` shows it as waiting, and only an attached, authorized client answers it. No observer means no approval.
- `stop` keeps the conversation and the worktree; ordinary `rm` removes a clean owned worktree and branch. A forced removal deletes the branch where git carries it out, and keeps it where only the folder could be deleted (R46). A stop that cannot be confirmed is not reported as done.
- A background launch that the service cannot acknowledge is not reported as backgrounded.
- An Agent call whose type is unknown, or whose declared tools leave nothing, is refused with the recorded refusal, as ADR 0066 lists.
- A fixture that records a case no Ryuzi test compares leaves its row `partial` or `measured`, with the fixture named in the gap.

## Testing decisions

- Print-mode delegation and background tasks are observed at AS3 with the mock Provider: the requests, the tool results and the stream records, against the fixtures under `tests/fixtures/background/`.
- The interactive views (R4 to R9, R31, R32, R44) are observed at AS2 on conhost (ADR 0001).
- Background Sessions, worktrees and their cleanup are observed at AS4 and AS5 in a temporary profile and repository: one writer, no duplicate Task, no unattended effect, and only owned resources removed.
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 36 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 36.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | The tools of background MCP tasks (McpTaskCheck, McpTaskShowQuestion, McpTaskResumePolling) are F12's, by the run notes' rule for the tools of background tasks | F12; F11 | F12 | agent's call |
| D2 | The task list tools (TaskCreate, TaskGet, TaskList, TaskUpdate) are F12's, because the root spec names "the task tools" among F12's tools; TodoWrite stays F08's | F12; F08 | F12 | agent's call |
| D3 | SendFile and the cross-session messages are F12's with SendMessage, because they are the same messaging; messages through Remote Control or the cloud are deferred (R21), and SendFile, behind a vendor flag that defaults off, is withdrawn (R77) | F12; F11 | F12 | agent's call |
| D4 | The internal handoff variables, `--parent-session-id` and `taskOutputMaxChars` share one withdrawn row under product-parity/D23 | one withdrawn row; one row each | one withdrawn row | agent's call |
| D5 | GetTask is withdrawn under product-parity/D46, because the reference registers it with `isEnabled(){return!1}` | withdrawn; in | withdrawn | agent's call |
| D6 | The background launch row (R39) carries `Deviates: ADR 0025`, because the reference's background Session defaults to auto mode, which Ryuzi does not offer; the request row (R55) carries `Deviates: ADR 0037` for the headers and product values | mark them; leave `in` | mark them | agent's call |
| D7 | The agent view gate (R52) carries `Deviates: ADR 0004`, because the variable is renamed into Ryuzi's namespace | mark it; leave `in` | mark it | agent's call |
| D8 | Teams, observer agents, coordinator mode, workflows and proactivity are `in`, because a user can turn each on locally with a variable or a setting (the run notes' rule for vendor flags) | in; not-copied | in | agent's call |
| D9 | `isolatePeerMachines`, the SendMessage `options`, `worktree.location` and the server-launched workflow commands are deferred to the server and web-app phase under product-parity/D5, D17 and D19 | deferred; in | deferred | agent's call |
| D10 | `skipWorkflowUsageWarning` is deferred to the server and web-app phase, whose first item is auto permission mode, because it only changes that mode (product-parity/D21) | deferred; in | deferred | agent's call |
| D11 | The F12 environment variables are the names of the two env-var searches that name sub-agents, agents, background work, the background service, worktrees, teams, tmux sessions of background work, workflows, cron, loops, proactivity, polling or MCP tasks, less those other families list and those of other subjects (Completeness) | this filter; every name read one by one | this filter | agent's call |
| D12 | `/fork` stays with F06, which names forking in its subjects and comes first in family order | F06; F12 | F06 | agent's call |
| D13 | Both Clients use one engine launcher. Background sub-agents run alongside the main conversation and one another. Supersede ADR 0072 when print mode changes (2026-12-21) | shared launcher or serial queue | shared launcher | the orchestrator's ruling under the owner's delegation |
| D14 | Offer command Monitor and persistent watches in the shell. Keep ws refused and R30 partial under ADR 0070 (2026-12-21). Note 2026-12-29: ADR 0092 leaves the persistent watch out, because the recorded tool does not offer it | command only or both sources | command only | the orchestrator's ruling under the owner's delegation |
| D15 | Run workflow scripts unchanged in a separate bounded QuickJS context behind an application port. Keep the highlighter separate (ADRs 0074 and 0085) (2026-12-21) | reuse QuickJS or add another runtime | reuse QuickJS | the orchestrator's ruling under the owner's delegation |
| D16 | Run workflow agents together through the shared launcher. One gate per run makes excess calls wait. Use the reference processor formula and RYUZI_WORKFLOW_MAX_CONCURRENT_AGENTS override (2026-12-21) | concurrent or serial | concurrent | the orchestrator's ruling under the owner's delegation |
| D17 | Ship deep-research with original prompts and the reference stages. Resolve custom workflows before plugin workflows and plugins before built-ins. At default settings only the user invokes the bundled command (2026-12-21) | ship the bundled workflow or omit it | ship it | the orchestrator's ruling under the owner's delegation |
| D18 | Defer SubagentHandback with auto permission mode under product-parity/D21. Both the spawning conversation and the derived child mode must be auto. Progress summaries remain in scope (2026-12-21) | defer R17 or offer it in default mode | defer R17 | the orchestrator's ruling under the owner's delegation |
| D19 | Continue a completed local sub-agent with its history on SendMessage, including a message pending when it finishes (2026-12-21) | resume or lose pending delivery | resume and notify again | the orchestrator's ruling under the owner's delegation |
| D20 | Read literal workflow metadata and scan refusal tokens without rewriting scripts. Use QuickJS compilation and interrupts. Track parser-dependent refusal differences in R66 (2026-12-21) | local reader or vendored parser | local reader and existing engine | the orchestrator's ruling under the owner's delegation |
| D21 | Expose named workflows as prompt commands. The Model makes the Workflow call under its normal permission rules (2026-12-21) | direct dispatch or prompt expansion | prompt expansion | the orchestrator's ruling under the owner's delegation |
| D22 | Keep the measured distinction between the print wait ceiling and a Bash Task’s own deadline (bg-wait-ceiling-print.json, ceiling and bashWithCeiling) (2026-12-21) | stop both or distinguish the deadlines | distinct deadlines | the orchestrator's ruling under the owner's delegation |
| D23 | Implement the service ownership contract in 16 before hosting Sessions. Use the recorded Client handoff without transferring journal ownership to an observer (2026-12-21) | second writer or replacement Client | replace the Client only | the orchestrator's ruling under the owner's delegation |
| D24 | Use the D13 launcher for in-process teammates. Keep idle members reachable and distinguish mailbox waiting from the bounded wait on print shutdown. Ticket 27 records the lifecycle in an ADR (2026-12-21). Note 2026-12-29: ADR 0093 has no team in print mode, so there is no wait on print shutdown | finish at idle or wait for messages | wait for messages | the orchestrator's ruling under the owner's delegation |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 36).
- Where Ryuzi puts worktrees and how its background service names its processes, pipes and profile files: open in the register, decided by a later ADR.

## Out of scope

- The record shapes of background and delegated work: F01.
- The hook events of sub-agents, tasks, teammates and worktrees: F10.
- Reading agent files and plugin agents as contributions: F10.
- The keybinding actions of the background views: F02.
- Cloud routines (`/schedule`, RemoteTrigger) and remote Sessions: F14.

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md); interaction contract part: [research/interaction-contract.md](research/interaction-contract.md)
- ADRs: [0004](../../adr/0004-own-profile-and-environment-namespace.md), [0005](../../adr/0005-project-settings-under-ryuzi-directory.md), [0025](../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md), [0037](../../adr/0037-keep-protocol-keys-and-substitute-product-values.md), [0059](../../adr/0059-give-other-vendors-models-the-task-tools-by-default.md), [0066](../../adr/0066-run-agent-files-as-agent-types-in-print-mode.md), [0070](../../adr/0070-offer-the-monitor-tool-to-print-modes-main-conversation.md), [0087](../../adr/0087-make-a-sessions-worktree-under-ryuzi-worktrees.md), [0088](../../adr/0088-run-workflow-scripts-in-a-bounded-quickjs-context.md), [0089](../../adr/0089-run-background-sessions-under-one-transient-service-per-profile.md), [0091](../../adr/0091-run-print-modes-background-sub-agents-beside-the-main-conversation.md), [0092](../../adr/0092-offer-the-monitor-tool-to-the-interactive-shell.md), [0093](../../adr/0093-run-in-process-teammates-on-the-sub-agent-launcher.md), [0094](../../adr/0094-run-a-type-whose-denials-take-its-last-tool-without-tools.md), [0096](../../adr/0096-run-a-sub-agent-on-what-was-chosen-for-it-and-record-what-it-ran-on.md), [0097](../../adr/0097-tell-a-workflow-agents-effort-and-name-a-plugins-workflows-after-the-plugin.md), [0098](../../adr/0098-open-a-workflows-agent-from-workflows-and-tell-its-effort.md), [0099](../../adr/0099-name-the-newest-model-of-a-sub-agents-model-family.md), [0100](../../adr/0100-let-a-person-send-sub-agents-to-another-provider.md)
