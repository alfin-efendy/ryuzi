---
id: f12-background-and-delegated-work/00
type: epic
title: "F12 background and delegated work"
status: in-progress
approved: "2026-12-21 by alfin-efendy (delegated to Claude)"
approved_digest: "sha256:c3b495fd68a8ab8ccf02ca2e7d0cae93a5d1b9970553c72aa104f045f4f40c17"
spec: docs/specs/2026-12-18-f12-background-and-delegated-work/spec.md
spec_digest: "sha256:40867a6682ab1859b7f5336c3190e224a73592519c94ccf4485136727d4826a6"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: F12 background and delegated work

## Outcome

Sub-agents, background tasks, background Sessions, teams, workflows, worktrees and scheduling behave in Ryuzi as in the reference (Claude Code 2.1.337), row by row, with the ledger showing the proof. Demo path: `make docs-index` shows no open F12 row without a ticket.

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
| 1 | 13 Print mode waits within its ceiling and the background switches apply | story | none | M | low | review |
| 1 | 14 Yield and Poll wait for and return background events | story | none | M | low | review |
| 1 | 16 A --bg launch starts the background service | story | none | M | medium | review |
| 1 | 22 -w creates a worktree and the worktree settings apply | story | none | M | medium | review |
| 1 | 30 A bounded QuickJS context runs a workflow body | task | none | M | high | review |
| 1 | 33 The Cron tools schedule prompts | story | none | M | low | review |
| 1 | 36 Delivered before this plan | task | none | XS | low | review |
| 1 | 37 Deferred to the server and web-app phase | story | none | M | low | review |
| 1 | 38 The engine launches background sub-agents for the shell | task | none | M | high | review |
| 2 | 03 The built-in agent types and the fork type are offered | story | 01 | M | low | review |
| 2 | 15 A tool server's long call runs as an MCP task | story | 13 | M | low | review |
| 2 | 17 agents --json, logs and stop work on background Sessions | story | 16 | M | low | review |
| 2 | 24 --tmux and the tmux hints | story | 16, 22 | M | low | review |
| 2 | 25 EnterWorktree and ExitWorktree | story | 22 | M | high | review |
| 2 | 34 ScheduleWakeup paces the dynamic /loop | story | 33 | M | low | review |
| 2 | 39 Print mode starts background sub-agents at launch | story | 38 | M | high | review |
| 2 | 41 Read workflow metadata without running the script | task | 30 | M | high | review |
| 2 | 42 Workflow scripts coordinate asynchronous calls and progress | task | 30 | M | high | review |
| 3 | 02 A background sub-agent launches, notifies and respects the limits | story | 01, 39 | M | high | review |
| 3 | 05 --agents and --agent define and run agent types | story | 03 | M | low | review |
| 3 | 09 ListAgents and SendMessage expose local recipients | story | 39 | M | high | review |
| 3 | 18 attach and --bg --resume reach a held conversation | story | 16, 17 | M | medium | review |
| 3 | 26 A sub-agent runs in a temporary worktree | story | 01, 22, 25 | M | high | review |
| 3 | 35 --proactivity sets how much the Session acts alone | story | 33, 34 | M | low | review |
| 3 | 43 Workflow launches an inline script as a background Task | story | 41, 42 | M | high | review |
| 4 | 04 A sub-agent's Model, effort and history follow the recorded order | story | 01, 05 | M | low | review |
| 4 | 06 Print mode reports background sub-agent progress | story | 02, 39 | M | high | review |
| 4 | 07 The shell offers the Agent tool and shows background agents | story | 02 | M | low | review |
| 4 | 10 Sessions on one machine exchange messages | story | 09 | M | medium | review |
| 4 | 19 The agent view and respawn manage background Sessions | story | 17, 05 | M | low | review |
| 4 | 20 /background, /stop and /daemon in the shell | story | 16, 18 | M | low | review |
| 4 | 27 Agent teams and teammate processes | story | 09 | M | medium | review |
| 4 | 28 Observer agents watch the Session | story | 05, 09 | M | low | review |
| 4 | 40 A background worktree waits for an attached Client | story | 16, 17, 18, 22 | S | high | review |
| 4 | 44 Workflow agents run together under a per-run limit | story | 38, 43 | M | high | review |
| 4 | 45 Run a trusted workflow by name | story | 43 | M | high | review |
| 4 | 56 Send a message to a running sub-agent | story | 01, 09 | M | high | review |
| 5 | 08 Agent views, expansion and sub-agent permission prompts in the shell | story | 07 | M | medium | review |
| 5 | 11 /subtask, /agents and /tasks in the shell | story | 03, 07 | M | low | review |
| 5 | 21 The disable switch and the launch requests of a background Session | story | 16, 19, 20 | M | low | review |
| 5 | 23 rm removes a background Session and bgIsolation chooses its folder | story | 16, 17, 22, 25, 40 | M | high | review |
| 5 | 29 Coordinator mode hands work to workers | story | 04, 09 | M | low | review |
| 5 | 46 Persist workflow scripts and run a readable scriptPath | story | 43, 45 | M | high | review |
| 5 | 47 Journal workflow calls and compute replay keys | story | 44 | M | high | review |
| 5 | 48 Select the Model and effort for workflow agents | story | 04, 44 | S | medium | review |
| 5 | 49 Narrow workflow agents by type and tool rules | story | 03, 05, 44 | S | high | review |
| 5 | 50 Run a workflow agent in a temporary worktree | story | 26, 44 | S | high | review |
| 5 | 51 Return validated objects from workflow agents | story | 44 | S | medium | review |
| 5 | 52 Hold same-prefix workflow agents for the first reply | story | 44 | S | high | review |
| 5 | 57 Resume a completed sub-agent with a message | story | 56 | M | high | review |
| 5 | 59 Stop a workflow and its agents through TaskStop | story | 44 | S | high | review |
| 6 | 53 Review and follow a Workflow call in the shell | story | 43, 44, 46 | M | high | review |
| 6 | 54 Resume an earlier workflow in the same Session | story | 46, 47, 59 | M | high | review |
| 7 | 31 The workflow switches, the size guideline and the ultracode keyword | story | 43, 44, 53 | M | low | review |
| 7 | 32 /workflows browses the running and completed workflows | story | 43, 53 | M | low | review |
| 7 | 58 Expand named workflow commands into prompts | story | 45, 53 | M | medium | review |
| 8 | 55 Run the bundled deep-research workflow by name | story | 51, 58 | M | high | review |

8 waves; at most 14 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 01 |
| R2 | 36 |
| R3 | 02, 38, 39 |
| R4 | 07 |
| R5 | 07, 38 |
| R6 | 02 |
| R7 | 07 |
| R8 | 08 |
| R9 | 08 |
| R10 | 03 |
| R11 | 03 |
| R12 | 04 |
| R13 | 36 |
| R14 | 05 |
| R15 | 05 |
| R16 | 08 |
| R17 | 37 |
| R18 | 09 |
| R19 | 09, 56, 57 |
| R20 | 10 |
| R21 | 37 |
| R22 | 06 |
| R23 | 02 |
| R24 | 04 |
| R25 | 11 |
| R26 | 11 |
| R27 | 36 |
| R28 | 13 |
| R29 | 36 |
| R30 | 12 |
| R31 | 36 |
| R32 | 11 |
| R33 | 13 |
| R34 | 13 |
| R35 | 14 |
| R36 | 15 |
| R37 | 36 |
| R39 | 16 |
| R40 | 16 |
| R41 | 17 |
| R42 | 19 |
| R43 | 17 |
| R44 | 18 |
| R45 | 17 |
| R46 | 23 |
| R47 | 18 |
| R48 | 19 |
| R49 | 20 |
| R50 | 20 |
| R51 | 20 |
| R52 | 21 |
| R53 | 24 |
| R54 | 23 |
| R55 | 21 |
| R56 | 22, 40 |
| R57 | 24 |
| R58 | 25 |
| R59 | 22 |
| R60 | 37 |
| R61 | 26 |
| R62 | 27 |
| R63 | 27 |
| R64 | 28 |
| R65 | 29 |
| R66 | 30, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 59 |
| R67 | 31 |
| R68 | 31 |
| R69 | 37 |
| R70 | 31 |
| R71 | 32 |
| R72 | 37 |
| R73 | 33 |
| R74 | 34 |
| R75 | 35 |
| R78 | 26 |
| R79 | 55 |
| R80 | 55, 58 |
| SC1 | 36 |
| SC2 | 36 |

## Risks and gates

- Start 38, 30 and 01 first. Start 22 as review capacity allows. Prioritize sub-agents and Workflow over the later background Session, team and scheduling work. Waves express dependencies. Limit concurrent work to what people can review.
- A person reviews every high-risk change, including worker state, script execution, approvals and removal of a worktree or branch. Keep one comparator process at a time. For recordings follow the measured behaviour over ticket wording and report differences.
- Ticket 39 supersedes ADR 0072 on landing and amends 0066. Ticket 12 amends 0070. Ticket 30 records the bounded script runtime. Ticket 16 records service names and ticket 22 records worktree placement.
- Land 02, 03, 05 and 26 one at a time against the shared Agent launch code. Do the same for 47 through 51 against 44’s callback. Rebase after each landing. Ticket 41 amends 30’s ADR. Ticket 26 amends 22’s ADR.
- Ticket 36 records earlier delivery and covers SC1 and SC2. Completed tickets retain their historical dependencies. Build against the current ledger, including partial gaps.
- Ticket 10 awaits local messaging decisions. Ticket 37 waits for host planning. R17 and R69 follow auto permission mode (product-parity/D21).

## Out of scope

- The record shapes of background and delegated work: F01.
- The hook events of sub-agents, tasks, teammates and worktrees: F10.
- Reading agent files and plugin agents as contributions: F10.
- The keybinding actions of the background views: F02.
- Plugin workflows (F10) and server-only `CLAUDE_WORKFLOW_NAME_ONLY` (R72, deferred).
- Cloud routines (`/schedule`, RemoteTrigger) and remote Sessions: F14.
