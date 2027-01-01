---
id: f12-background-and-delegated-work/00
type: epic
title: "F12 background and delegated work"
status: in-progress
approved: "2026-12-29 by alfin-efendy (delegated to the orchestrator)"
approved_digest: "sha256:e61f386ff54fb919312b85d04c4b1ef8fb1f93b2f7e743a972984e15766dbf34"
spec: docs/specs/2026-12-18-f12-background-and-delegated-work/spec.md
spec_digest: "sha256:b8ac4b885c1ea083023921e23bf0ce80c56511de410ec8c61d064237d08fb85f"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: F12 background and delegated work

## Outcome

Sub-agents, background tasks, background Sessions, teams, workflows, worktrees and scheduling behave in Ryuzi as in the reference (Claude Code 2.1.358), row by row, with the ledger showing the proof. Demo path: `make docs-index` shows no open F12 row without a ticket.

## Why

The family's open work, cut from its approved spec. Spec: f12-background-and-delegated-work Summary, Intent and success.

## Success criteria

- SC1: an agent picks any row of the surface list and finds its requirement and ledger state (ticket 36).
- SC2: `spec.mjs check` and `make docs-check` pass for the family folder (ticket 36).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- One writer per Session: a detach succeeds only after the background service owns the Session, and a second writer is refused (product-parity, "Detached work: owner and observers").

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 A sub-agent call carries the full recorded Agent schema | story | none | M | low | review |
| 1 | 12 The Monitor tool delivers output lines as notifications | story | none | M | high | review |
| 1 | 13 Read finished Bash output and apply background switches | story | none | M | high | review |
| 1 | 14 Yield and Poll wait for and return background events | story | none | M | high | review |
| 1 | 16 Start a transient service and acknowledge a background launch | story | none | M | high | review |
| 1 | 22 -w creates a worktree and the worktree settings apply | story | none | M | medium | review |
| 1 | 30 A bounded QuickJS context runs a workflow body | task | none | M | high | review |
| 1 | 33 The Cron tools schedule prompts | story | none | M | high | review |
| 1 | 36 Delivered before this plan | task | none | XS | low | review |
| 1 | 37 Rows that wait for a later phase | story | none | M | low | review |
| 1 | 38 The engine launches background sub-agents for the shell | task | none | M | high | review |
| 1 | 101 Up to 64 sub-agents run at once, and a stalled one ends by itself | story | none | M | medium | review |
| 1 | 102 A message resumes an ended or stopped sub-agent, also after a restart | story | none | M | high | review |
| 1 | 103 A reopened Session tells once what the last one left unfinished | story | none | M | medium | review |
| 1 | 104 A message moves only an old command, and a sub-agent stops what it started | story | none | M | high | review |
| 1 | 105 Teammates reach sub-agents, and their views show what waits | story | none | M | medium | review |
| 1 | 106 Workflow agents, observers and teammates have the tools of the tool servers | story | none | M | high | review |
| 1 | 107 A print run ends when its background work is done | story | none | M | high | review |
| 1 | 108 stream-json tells of workflows, moved calls and long commands | story | none | M | medium | review |
| 1 | 109 Ctrl+B moves a waiting sub-agent to the background | story | none | S | medium | review |
| 1 | 110 A command that a limit stopped may be started again | story | none | M | medium | review |
| 1 | 111 Background commands take the full Session ID and restart an old version | story | none | M | medium | review |
| 1 | 112 The agent view's composer runs its own commands | story | none | M | medium | review |
| 1 | 113 Two settings say how the agent view opens | story | none | S | low | review |
| 1 | 114 The agent view finds, names, pins and groups Sessions | story | none | M | low | review |
| 1 | 115 The reply box answers a question and keeps its Session | story | none | M | medium | review |
| 1 | 116 Opening a background Session shows its conversation at once | story | none | M | medium | review |
| 1 | 117 A running command goes on when its Session moves to the background | story | none | M | high | review |
| 1 | 120 --bg takes stdin, a shell command and the remaining options | story | none | M | medium | review |
| 1 | 121 An idle background Session gives its process back and wakes on demand | story | none | M | high | review |
| 1 | 122 A new worktree gets its ignored files and the repository's git hooks | story | none | M | high | review |
| 1 | 123 A worktree that holds work or is in use is never removed | story | none | M | high | review |
| 1 | 124 An isolated sub-agent never goes on in the main checkout | story | none | S | high | review |
| 1 | 125 A Session in a worktree keeps its writes out of the shared checkout | story | none | M | high | review |
| 1 | 126 A repository without commits is edited directly, and outside git nothing is asked in vain | story | none | S | medium | review |
| 1 | 127 A worktree uses the trust, memory and servers of its main checkout | story | none | M | high | review |
| 1 | 128 p resumes a stopped or failed workflow, and finished agents do not run again | story | none | M | high | review |
| 1 | 129 A workflow rides out a throttled reply, and one of its agents can be stopped alone | story | none | M | medium | review |
| 1 | 130 Ultracode is switched and shown in the shell | story | none | M | medium | review |
| 1 | 131 A scheduled job runs once for each match, and only a loop is shown as a loop | story | none | M | medium | review |
| 1 | 132 A warning names the files that ask for sub-agents | story | none | S | low | review |
| 1 | 133 A held message can always be delivered, and a sender learns to slow down | story | none | M | medium | review |
| 1 | 134 Small recorded differences of delegated work are closed | story | none | M | low | review |
| 1 | 135 The main conversation runs in full as the agent it names | story | none | M | high | review |
| 1 | 136 A Monitor's ends, stops and rows in the shell are the recorded ones | story | none | M | medium | review |
| 1 | 137 Coordinator mode works with an agent, a workflow and tool servers | story | none | S | low | review |
| 1 | 138 A changed workflow setting acts in the open Session, and a rule stops at xargs | story | none | M | medium | review |
| 1 | 139 A resumed Session keeps what it was told of its proactivity | story | none | M | medium | review |
| 1 | 140 An attached Session draws straight rows, and a killed attach leaves a usable terminal | story | none | S | medium | review |
| 1 | 141 A background Session asks for the trust of its folder | story | none | S | medium | review |
| 1 | 142 Deep research handles overlapping searches and mixed claims as recorded | story | none | S | low | review |
| 1 | 143 A sub-agent's Model family follows the default-Model variables and tells where it stepped down | story | none | S | low | review |
| 2 | 03 The built-in agent types and the fork type are offered | story | 01 | M | low | review |
| 2 | 15 Move a long MCP call into the background in print mode | story | 13 | M | high | review |
| 2 | 24 --tmux and the tmux hints | story | 22 | S | low | review |
| 2 | 25 EnterWorktree and ExitWorktree | story | 22 | M | high | review |
| 2 | 34 ScheduleWakeup paces the dynamic /loop | story | 33 | M | high | review |
| 2 | 39 Print mode starts background sub-agents at launch | story | 38 | M | high | review |
| 2 | 41 Read workflow metadata without running the script | task | 30 | M | high | review |
| 2 | 42 Workflow scripts coordinate asynchronous calls and progress | task | 30 | M | high | review |
| 2 | 63 Host the background Session in a Windows pseudo-console | story | 16 | M | high | review |
| 2 | 84 Run durable scheduled jobs in a later Session | story | 33 | M | high | review |
| 2 | 118 Sub-agents and scheduled jobs go on when a Session moves to the background | story | 102, 117 | M | high | review |
| 3 | 02 A background sub-agent launches, notifies and respects the limits | story | 01, 39 | M | high | review |
| 3 | 05 --agents and --agent define and run agent types | story | 03 | M | low | review |
| 3 | 09 ListAgents and SendMessage expose local recipients | story | 39 | M | high | review |
| 3 | 17 List and stop background Sessions on a pipe | story | 63 | M | high | review |
| 3 | 26 A sub-agent runs in a temporary worktree | story | 01, 22, 25 | M | high | review |
| 3 | 35 --proactivity sets how much the Session acts alone | story | 33, 34 | S | low | review |
| 3 | 43 Workflow launches an inline script as a background Task | story | 41, 42 | M | high | review |
| 3 | 60 Check a background MCP Task without excessive polling | story | 15 | S | high | review |
| 3 | 61 Show an MCP question and resume stopped polling | story | 15 | M | high | review |
| 3 | 62 Move a slow MCP call in the shell | story | 15 | S | high | review |
| 3 | 64 Restart a crashed background worker from its journal | story | 63 | S | high | review |
| 3 | 80 Enter and leave a worktree from the shell | story | 25 | M | high | review |
| 3 | 85 Let a loop follow loop.md, end by itself and survive a resume | story | 34, 84 | M | medium | review |
| 3 | 119 Moving to the background asks before it stops work and keeps what it cannot save | story | 118 | M | high | review |
| 4 | 04 A sub-agent's Model, effort and history follow the recorded order | story | 01, 05 | M | low | review |
| 4 | 06 Print mode reports background sub-agent progress | story | 02, 39 | M | high | review |
| 4 | 07 The shell offers the Agent tool and shows background agents | story | 02 | M | low | review |
| 4 | 18 Attach a Client and hand off a background screen | story | 17 | M | high | review |
| 4 | 19 Restart selected background Sessions with respawn | story | 17 | M | high | review |
| 4 | 27 Run in-process teammates alongside the lead | story | 01, 09 | M | high | review |
| 4 | 28 Observer agents watch the Session | story | 05, 09 | M | high | review |
| 4 | 44 Workflow agents run together under a per-run limit | story | 38, 43 | M | high | review |
| 4 | 45 Run a trusted workflow by name | story | 43 | M | high | review |
| 4 | 56 Send a message to a running sub-agent | story | 01, 09 | M | high | review |
| 4 | 65 Replay a background screen with logs | story | 17 | M | high | review |
| 4 | 67 List and dispatch Sessions in the agent view | story | 17 | M | high | review |
| 4 | 71 Register a Session inbox for local peers | story | 17 | M | high | review |
| 4 | 76 Apply a definition's permission mode and skills to a sub-agent | story | 05 | M | high | review |
| 4 | 81 Resume a Session in the worktree it was in | story | 80 | S | high | review |
| 4 | 82 Move any server's slow call and send the next one at once | story | 62 | M | high | review |
| 4 | 83 Run /batch from the shell | story | 26 | S | medium | review |
| 4 | 93 Show the names of agents and monitors as recorded | story | 05, 09, 12 | S | low | review |
| 5 | 08 Agent views, expansion and sub-agent permission prompts in the shell | story | 07 | M | medium | review |
| 5 | 10 Sessions on one machine exchange messages | story | 09, 71 | M | high | review |
| 5 | 11 /subtask, /agents and /tasks in the shell | story | 03, 07 | M | low | review |
| 5 | 29 Coordinator mode hands work to workers | story | 04, 09 | M | high | review |
| 5 | 40 A background worktree waits for an attached Client | story | 18, 22 | S | high | review |
| 5 | 46 Persist workflow scripts and run a readable scriptPath | story | 43, 45 | M | high | review |
| 5 | 47 Journal workflow calls and compute replay keys | story | 44 | M | high | review |
| 5 | 48 Select the Model and effort for workflow agents | story | 04, 44 | S | medium | review |
| 5 | 49 Narrow workflow agents by type and tool rules | story | 03, 05, 44 | S | high | review |
| 5 | 50 Run a workflow agent in a temporary worktree | story | 26, 44 | S | high | review |
| 5 | 51 Return validated objects from workflow agents | story | 44 | S | medium | review |
| 5 | 52 Hold same-prefix workflow agents for the first reply | story | 44 | S | high | review |
| 5 | 57 Resume a completed sub-agent with a message | story | 56 | M | high | review |
| 5 | 59 Stop a workflow and its agents through TaskStop | story | 44 | S | high | review |
| 5 | 66 Continue or copy a conversation with --bg --resume | story | 18 | M | high | review |
| 5 | 68 Apply agent view options to dispatched Sessions | story | 05, 67 | M | high | review |
| 5 | 69 Bound the print shutdown wait for a team | story | 27 | M | high | review |
| 5 | 70 Select teammate mode and parse a teammate launch | story | 27 | S | high | review |
| 5 | 77 Give a sub-agent the tools of its servers | story | 76 | M | high | review |
| 5 | 78 Offer the fork type and worktree isolation in the shell | story | 07, 26 | M | high | review |
| 6 | 20 /background, /stop and /daemon in the shell | story | 40, 66 | M | high | review |
| 6 | 23 rm removes a background Session and bgIsolation chooses its folder | story | 25, 40, 65 | M | high | review |
| 6 | 53 Review and follow a Workflow call in the shell | story | 43, 44, 46 | M | high | review |
| 6 | 54 Resume an earlier workflow in the same Session | story | 46, 47, 59 | M | high | review |
| 6 | 72 Show a sub-agent's replies and tool calls in its view | story | 08 | M | medium | review |
| 6 | 75 Wake a background Session where it stood | bug | 18, 19, 40, 64 | M | high | review |
| 6 | 79 Apply the background switches to sub-agents in the shell | story | 13, 78 | S | medium | review |
| 6 | 90 Choose and open a Session in the agent view | story | 67, 68 | M | high | review |
| 6 | 92 Take launch options with --bg, and answer --help | story | 16, 68 | M | high | review |
| 6 | 94 Let sub-agents send messages to each other and to the main conversation | story | 56, 57 | M | high | review |
| 6 | 95 Tell a sender what became of its message to another Session | story | 10, 71 | M | high | review |
| 6 | 100 Clean up worktrees that no agent uses any more | story | 26, 50 | S | high | review |
| 7 | 21 The disable switch and the launch requests of a background Session | story | 20, 67 | M | high | review |
| 7 | 31 The workflow switches, the size guideline and the ultracode keyword | story | 43, 44, 53 | M | low | review |
| 7 | 32 /workflows browses the running and completed workflows | story | 43, 53 | M | low | review |
| 7 | 58 Expand named workflow commands into prompts | story | 45, 53 | M | medium | review |
| 7 | 73 Stop a workflow run from its row with x | story | 53, 59 | S | medium | review |
| 7 | 74 Show a running sub-agent's spinner and progress summary in the shell | story | 06, 72 | M | high | review |
| 7 | 86 List all running work at exit and offer to move it | story | 20, 33, 80 | M | high | review |
| 7 | 91 Leave for the agent view with ←, and reply or remove there | story | 18, 20, 23, 90 | M | high | review |
| 7 | 96 Resume a stopped teammate and tell it what its work did | story | 27, 57, 69, 94 | M | high | review |
| 7 | 98 Run observer agents in the shell | story | 28, 79 | M | medium | review |
| 7 | 99 Name every agent option in the Workflow tool's description | story | 49, 54 | S | low | review |
| 8 | 55 Run the bundled deep-research workflow by name | story | 51, 58 | M | high | review |
| 8 | 87 Hand over what the person set in the shell | story | 20, 86 | M | high | review |
| 8 | 88 Stop, pause and save a run from the workflow panel | story | 32, 73 | M | medium | review |
| 8 | 97 Interrupt a teammate's Turn and compact its history | story | 96 | M | medium | review |
| 9 | 89 View, restart and filter a run's agents in the workflow panel | story | 88 | M | medium | review |

9 waves; at most 52 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 01, 101 |
| R2 | 36 |
| R3 | 02, 38, 39, 107 |
| R4 | 07 |
| R5 | 07, 38 |
| R6 | 02 |
| R7 | 07, 102, 104 |
| R8 | 08, 72, 74, 103, 104, 134 |
| R9 | 08 |
| R10 | 03, 134 |
| R11 | 03, 78, 102, 109 |
| R12 | 04, 78, 143 |
| R13 | 36 |
| R14 | 05, 76, 77, 106 |
| R15 | 05, 93, 135 |
| R16 | 08 |
| R17 | 37 |
| R18 | 09, 93, 134 |
| R19 | 09, 56, 57, 94, 96, 102, 104, 105 |
| R20 | 10, 71, 95, 133 |
| R21 | 37 |
| R22 | 06, 74, 134 |
| R23 | 02, 101 |
| R24 | 04, 132 |
| R25 | 11 |
| R26 | 11 |
| R27 | 36, 110 |
| R28 | 13 |
| R29 | 36, 104 |
| R30 | 12, 93, 136 |
| R31 | 36, 103 |
| R32 | 11 |
| R33 | 13, 107 |
| R34 | 13, 79, 108, 109, 110 |
| R35 | 14, 37 |
| R36 | 15, 60, 61, 62, 82, 86, 103, 108, 134 |
| R37 | 36, 105 |
| R39 | 16, 63, 92, 120, 141 |
| R40 | 16, 17, 63, 64, 75, 121 |
| R41 | 17, 115 |
| R42 | 67, 68, 75, 90, 91, 111, 112, 115, 116 |
| R43 | 65, 92, 111, 116 |
| R44 | 18, 75, 91, 111, 116, 140 |
| R45 | 17, 111 |
| R46 | 23, 91, 123 |
| R47 | 66, 120 |
| R48 | 19, 75, 111 |
| R49 | 20, 87, 117, 118, 119 |
| R50 | 20 |
| R51 | 20 |
| R52 | 21 |
| R53 | 24 |
| R54 | 23, 126 |
| R55 | 21 |
| R56 | 22, 40, 75, 81, 122 |
| R57 | 24 |
| R58 | 25, 80, 81, 123, 125, 126 |
| R59 | 22 |
| R60 | 37 |
| R61 | 26, 78, 100, 122, 123, 124 |
| R62 | 27, 69, 70, 96, 97, 105 |
| R63 | 70, 135 |
| R64 | 28, 98, 106 |
| R65 | 29, 137 |
| R66 | 30, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 59, 73, 99, 100, 101, 108, 128, 129, 138 |
| R67 | 31, 138 |
| R68 | 31, 138 |
| R69 | 37 |
| R70 | 31, 130 |
| R71 | 32, 88, 89, 128, 134 |
| R72 | 37 |
| R73 | 33, 84, 86, 117, 118, 131 |
| R74 | 34, 85, 103, 131 |
| R75 | 35, 139 |
| R78 | 26, 83, 134 |
| R79 | 55, 142 |
| R80 | 55, 58, 134 |
| R81 | 122 |
| R82 | 127 |
| R83 | 113 |
| R84 | 114 |
| R85 | 103 |
| R86 | 37 |
| R88 | 37 |
| SC1 | 36 |
| SC2 | 36 |

## Risks and gates

- Start 38, 30 and 01 first. Start 22 as review capacity allows. Prioritize sub-agents and Workflow over the later background Session, team and scheduling work. Waves express dependencies. Limit concurrent work to what people can review.
- A person reviews every high-risk change, including worker state, script execution, approvals and removal of a worktree or branch. Keep one comparator process at a time. For recordings follow the measured behaviour over ticket wording and report differences.
- Ticket 39 supersedes ADR 0072 on landing and amends 0066. Ticket 12 amends 0070. Ticket 30 records the bounded script runtime. Ticket 16 records service discovery, ownership and lifetime. Ticket 22 records worktree placement. Ticket 27 records the teammate lifecycle on 38’s launcher.
- Land 02, 03, 05 and 26 one at a time against the shared Agent launch code. Do the same for 47 through 51 against 44’s callback. Rebase after each landing. Ticket 41 amends 30’s ADR. Ticket 26 amends 22’s ADR.
- Ticket 36 records earlier delivery and covers SC1 and SC2. Completed tickets retain their historical dependencies. Build against the current ledger, including partial gaps.
- Ticket 71 registers the local inbox after 17. Ticket 10 uses that inbox and 09’s recipient lookup. Ticket 37 waits for host planning. R17 and R69 follow auto permission mode (product-parity/D21). R86 and R88 wait for further platforms.
- Tickets 101 to 143 bring the family to 2.1.358 and close what no open ticket held. Start with the faults that a person meets: 104, 107, 123, 124, 126 and 131, and with the small 101 and 111. Each records 2.1.358 first, and the recordings of one harness run one after another.
- 117 writes the ADR on the owner of a command that outlives its shell and comes before 118 and 119. 118 also needs 102. 112 to 116 change the agent view: land them one at a time. So do 122 to 127 with the worktree code, and 128 and 129 with the journal of a workflow. 112 and 120 both start a Session that runs a shell command: the first of them builds it, and 111 tests its restart.
- 135 to 139 and 142 mostly measure what was read from the source, and are good to run beside others. 135 is risk high, because a definition can name a permission mode. 140 changes the Client that 111, 115 and 116 also change, and 141 the launch that 120 changes. 143 is a draft until f04-provider-access-and-models/15 and 19 are done.
- 104 amends ADR 0058, 117 and 121 amend ADR 0089, and 128 amends ADR 0088 when the chain of replay keys changes.
- Merge changes to the same tool table or ledger row one at a time. Keep R33’s delivered proof. For Sessions start with 16, then 63 and 17. Ticket 18 adds attachment. Replay the imported concurrent captures locally. End every recording with its Sessions stopped.

## Out of scope

- The record shapes of background and delegated work: F01.
- The hook events of sub-agents, tasks, teammates and worktrees: F10.
- Reading agent files and plugin agents as contributions: F10.
- The keybinding actions of the background views: F02.
- Plugin workflows (F10) and server-only `CLAUDE_WORKFLOW_NAME_ONLY` (R72, deferred).
- Cloud routines (`/schedule`, RemoteTrigger) and remote Sessions: F14.
