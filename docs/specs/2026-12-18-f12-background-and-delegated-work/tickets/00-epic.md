---
id: f12-background-and-delegated-work/00
type: epic
title: "F12 background and delegated work"
status: in-progress
approved: "2026-12-18 by alfin-efendy (delegated to Claude)"
approved_digest: "sha256:5846843bd3759e31aa286067be94c45ff8c364f93b092c6e8f9f25f4aa2f61ea"
spec: docs/specs/2026-12-18-f12-background-and-delegated-work/spec.md
spec_digest: "sha256:e0bf988aa97435cb9aa0926fa98f0d97061e53b86242d7fcbfd9bdfcf380bc40"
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
| 1 | 12 The Monitor tool delivers output lines as notifications | story | none | M | low | review |
| 1 | 13 Print mode waits within its ceiling and the background switches apply | story | none | M | low | review |
| 1 | 14 Yield and Poll wait for and return background events | story | none | M | low | review |
| 1 | 16 A --bg launch starts the background service | story | none | M | medium | review |
| 1 | 30 The Workflow tool runs scripts and named workflows | story | none | M | medium | review |
| 1 | 33 The Cron tools schedule prompts | story | none | M | low | review |
| 1 | 36 Delivered before this plan | task | none | XS | low | review |
| 1 | 37 Deferred to the server and web-app phase | story | none | M | low | review |
| 2 | 02 A background sub-agent launches, notifies and respects the limits | story | 01 | M | medium | review |
| 2 | 03 The built-in agent types and the fork type are offered | story | 01 | M | low | review |
| 2 | 15 A tool server's long call runs as an MCP task | story | 13 | M | low | review |
| 2 | 17 agents --json, logs and stop work on background Sessions | story | 16 | M | low | review |
| 2 | 31 The workflow switches, the size guideline and the ultracode keyword | story | 30 | M | low | review |
| 2 | 32 /workflows browses the running and completed workflows | story | 30 | M | low | review |
| 2 | 34 ScheduleWakeup paces the dynamic /loop | story | 33 | M | low | review |
| 3 | 05 --agents and --agent define and run agent types | story | 03 | M | low | review |
| 3 | 06 A background sub-agent hands back its report and reports progress | story | 02 | M | low | review |
| 3 | 07 The shell offers the Agent tool and shows background agents | story | 02 | M | low | review |
| 3 | 09 ListAgents and SendMessage reach a named agent | story | 02 | M | low | review |
| 3 | 18 attach and --bg --resume reach a held conversation | story | 16, 17 | M | medium | review |
| 3 | 35 --proactivity sets how much the Session acts alone | story | 33, 34 | M | low | review |
| 4 | 04 A sub-agent's Model, effort and history follow the recorded order | story | 01, 05 | M | low | review |
| 4 | 08 Agent views, expansion and sub-agent permission prompts in the shell | story | 07 | M | medium | review |
| 4 | 10 Sessions on one machine exchange messages | story | 09 | M | medium | review |
| 4 | 11 /subtask, /agents and /tasks in the shell | story | 03, 07 | M | low | review |
| 4 | 19 The agent view and respawn manage background Sessions | story | 17, 05 | M | low | review |
| 4 | 20 /background, /stop and /daemon in the shell | story | 16, 18 | M | low | review |
| 4 | 22 -w creates a worktree and the worktree settings apply | story | 16, 17, 18 | M | medium | review |
| 4 | 27 Agent teams and teammate processes | story | 09 | M | medium | review |
| 4 | 28 Observer agents watch the Session | story | 05, 09 | M | low | review |
| 5 | 21 The disable switch and the launch requests of a background Session | story | 16, 19, 20 | M | low | review |
| 5 | 24 --tmux and the tmux hints | story | 16, 22 | M | low | review |
| 5 | 25 EnterWorktree and ExitWorktree | story | 22 | M | low | review |
| 5 | 29 Coordinator mode hands work to workers | story | 04, 09 | M | low | review |
| 6 | 23 rm removes a background Session and bgIsolation chooses its folder | story | 16, 22, 25 | M | high | review |
| 6 | 26 A sub-agent runs in a temporary worktree | story | 01, 22, 25 | M | low | review |

6 waves; at most 9 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 01 |
| R2 | 36 |
| R3 | 02 |
| R4 | 07 |
| R5 | 07 |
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
| R17 | 06 |
| R18 | 09 |
| R19 | 09 |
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
| R56 | 22 |
| R57 | 24 |
| R58 | 25 |
| R59 | 22 |
| R60 | 37 |
| R61 | 26 |
| R62 | 27 |
| R63 | 27 |
| R64 | 28 |
| R65 | 29 |
| R66 | 30 |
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
| SC1 | 36 |
| SC2 | 36 |

## Risks and gates

- 23 deletes a worktree and a branch: risk high, and a person reviews it.
- 36 is written with status done, the one exception to the ticket format that the root spec allows (D29). It adds no work.
- The waves are wide (up to 14 tickets). The owner caps how many run at once by how many changes can be reviewed; the first to start are 01, 16, 22, 30 and 33, which open the longest chains.
- 37 is a draft until the server and web-app phase is planned. Its first item is auto permission mode (product-parity/D21), which R69 waits for.
- Agent's calls: the 35 work tickets group rows that one change delivers together; each edge is a need for the code of the earlier ticket; 36 also covers SC1 and SC2.
- Where Ryuzi puts worktrees and how its background service names processes, pipes and profile files is left to the builder of 16, 22 and 23, who records it in an ADR.

## Out of scope

- The record shapes of background and delegated work: F01.
- The hook events of sub-agents, tasks, teammates and worktrees: F10.
- Reading agent files and plugin agents as contributions: F10.
- The keybinding actions of the background views: F02.
- Cloud routines (`/schedule`, RemoteTrigger) and remote Sessions: F14.
