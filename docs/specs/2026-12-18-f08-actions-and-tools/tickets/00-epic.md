---
id: f08-actions-and-tools/00
type: epic
title: "Cut the open work of F08 Actions and tools into tickets"
status: in-progress
approved: "2026-12-18 by alfin-efendy (delegated to Claude)"
approved_digest: "sha256:51d57f028cc8341d2d20ed90a8eb125769d6ce7c181841df5fa94a4813fbbdfb"
spec: docs/specs/2026-12-18-f08-actions-and-tools/spec.md
spec_digest: "sha256:aab18f807def77534c56c7cba0054400831cd325b4cb28b79a1e97157a2c1b74"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F08 Actions and tools into tickets

## Outcome

A returning user finds, for each open requirement of F08, one ticket that builds it, and for each delivered requirement the record that it is done. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f08-actions-and-tools Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` requirement its state, proof or gap, and ticket (ticket 01 for a delivered row, the ticket of the ledger's cell for an open one).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- Bash's recorded limits: a default timeout of 120000 ms, a maximum of 600000 ms, and 30000 characters of output inline (`tests/fixtures/authorization/bash-process-control-print.json`).

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 Bash timeouts and background moves follow the reference | story | none | M | medium | review |
| 1 | 03 The Bash shell follows its variables | story | none | M | medium | review |
| 1 | 04 The Bash file diff and /diff show what the reference shows | story | none | M | medium | review |
| 1 | 05 Read takes pages, parts of a notebook and the read limit variables | story | none | M | low | review |
| 1 | 06 Glob and Grep follow their variables | story | none | M | low | review |
| 1 | 07 WebFetch and WebSearch follow their variables | story | none | M | low | review |
| 1 | 09 ToolSearch follows the tool search variables | story | none | S | low | review |
| 1 | 10 --tools sets the tool set and read-only calls run together | story | none | M | medium | review |
| 1 | 11 The PowerShell tool runs under its gate | story | none | M | medium | review |
| 1 | 12 The LSP tool answers once a language server has connected | story | none | M | medium | review |
| 1 | 13 TodoWrite replaces the checklist where its gates allow | story | none | M | medium | review |
| 1 | 14 Plan mode matches its recordings, plan files and options | story | none | M | medium | review |
| 1 | 15 The mode and prompt options, and the setting that denies in place of asking, act as recorded | story | none | M | medium | review |
| 1 | 16 The mode cycle and the Bash, file and web prompts match their recordings | story | none | M | low | review |
| 1 | 17 Pending prompts, sub-agent calls and the waiting notice match the reference | story | none | M | medium | review |
| 1 | 18 File checkpoints follow their settings and variables | story | none | S | low | review |
| 1 | 21 The ReportFindings tool is offered and answers as recorded | story | none | S | low | review |
| 1 | 22 SendUserMessage and SendUserFile deliver in brief mode | story | none | M | medium | review |
| 1 | 23 A print run in REPL mode runs a script that calls the tools | story | none | M | high | review |
| 1 | 24 The Monitor command prompt matches its recording | story | none | S | low | review |
| 1 | 25 Hold the deferred rows of actions and tools | story | none | M | low | review |
| 1 | 26 Read-only Bash commands run without a question | story | none | M | high | review |
| 1 | 27 A removal that could destroy more than it names is refused or asked about in every mode | story | none | M | high | review |
| 1 | 28 A change to a protected file asks first | story | none | M | high | review |
| 1 | 29 Accept edits asks before a move, and shortcuts and system files ask first | story | none | S | medium | review |
| 1 | 30 Bash on Windows takes a command and its output whole | story | none | M | medium | review |
| 1 | 31 Long Bash output keeps to the reference's limits | story | none | S | medium | review |
| 1 | 32 The question dialog takes an answer in the user's own words | story | none | M | medium | review |
| 1 | 33 A prompt waits while the composer holds an unsent message | story | none | M | medium | review |
| 1 | 34 The Bash prompt names its folder, and a refusal tells what was refused | story | none | S | low | review |
| 1 | 35 The /diff panel has a tab for each repository of the Session | story | none | M | medium | review |
| 1 | 36 Grep and Glob find what the reference finds | story | none | M | medium | review |
| 1 | 37 A file change keeps what it should not touch | story | none | M | medium | review |
| 1 | 38 A run that requires a sandbox does not start without one | story | none | M | medium | review |
| 1 | 40 Bash starts with the user's aliases, functions and PATH | story | none | M | medium | review |
| 1 | 43 A run inside another sandbox trusts its folder and goes on through overloads | story | none | S | medium | review |
| 2 | 08 AskUserQuestion matches its recordings and its timeout | story | 32 | M | low | review |
| 2 | 41 The sandbox commands, tool input and settings answer that there is no sandbox | story | 38 | M | medium | review |
| 2 | 42 Managed settings can require a sandbox or leave a platform out | story | 38 | S | medium | review |
| 2 | 44 A REPL script has the helpers of the reference and can go on in the background | story | 23 | M | medium | review |
| 2 | 45 The shell asks once before REPL mode comes on, and shows what a script does | story | 23 | M | medium | review |

2 waves; at most 37 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 01, 30 |
| R2 | 02 |
| R3 | 31 |
| R4 | 02 |
| R5 | 03 |
| R6 | 04 |
| R7 | 27 |
| R8 | 01, 26 |
| R9 | 25 |
| R10 | 11 |
| R11 | 05 |
| R12 | 01, 37 |
| R13 | 01, 37 |
| R14 | 06, 36 |
| R15 | 06, 36 |
| R16 | 01, 37 |
| R17 | 12 |
| R18 | 07 |
| R19 | 07 |
| R20 | 08, 32 |
| R21 | 13 |
| R22 | 09 |
| R23 | 10 |
| R24 | 10 |
| R25 | 01 |
| R26 | 14 |
| R27 | 14 |
| R28 | 14 |
| R29 | 01, 15, 29 |
| R30 | 15 |
| R31 | 16 |
| R32 | 25 |
| R33 | 15 |
| R34 | 15 |
| R35 | 16, 34 |
| R36 | 16 |
| R37 | 16 |
| R38 | 17, 33, 34 |
| R39 | 01 |
| R40 | 01, 34 |
| R41 | 17 |
| R42 | 17, 33 |
| R43 | 25 |
| R44 | 04, 35 |
| R45 | 18 |
| R46 | 38, 41, 42 |
| R47 | 25 |
| R48 | 25 |
| R49 | 25 |
| R50 | 21 |
| R51 | 21 |
| R52 | 22 |
| R53 | 23, 44, 45 |
| R54 | 24 |
| R57 | 25 |
| R58 | 29 |
| R59 | 28 |
| R60 | 40 |
| R61 | 25 |
| R62 | 43 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The tickets share the tool registry, the permission layer and the launch parser, so most have no edges: each changes its own rows and a merge conflict is a few lines. Agent's call: the owner may chain them in number order instead.
- The real sandbox waits until after the first release (product-parity/D52), so 19, 20 and 39 are cancelled and 25 holds their rows. 38, 41, 42 and 43 build what Ryuzi says and does without one, and 38 goes first, because today a setting that requires a sandbox passes in silence. 41 and 42 wait for 38, whose reason they print. 42 stays draft until f09-settings-and-policy/26 reads managed settings.
- The tickets whose first criterion records the reference need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- 26, 27 and 28 are risk high: 26 lets commands run that ask today, and 27 and 28 close removals and edits that run today without a question. 27 and 28 are worth building first. 26, 27, 28 and 29 change the same decision of a Bash command, so each keeps the recordings of the others green.
- 02, 03, 04, 10, 11, 12, 13, 14, 15, 17, 22, 29 to 33, 35 to 38, 40 to 45 are risk medium: each changes a decision, a launch path or a request that other tickets also touch.
- 08 waits for 32, because its countdown is drawn in the dialog that 32 brings.
- 23 begins with a probe of 2.1.358 (ADR 0107). When the reference does not turn REPL mode on, 23 ends there and cancels 44 and 45. When it does, the rest of 23 needs the `--settings` source of f09-settings-and-policy/03, so that ticket goes first. 23 is risk high: its scripts make calls that nobody typed, and each must be decided on its own.
- 01 recorded R1, R8, R12, R13, R16, R29 and R40 as delivered before the plan. 2.1.358 or the source opened them again, and the ledger names the ticket of each.
- 25 stays draft: R9 is deferred to the further platforms phase, R32 to the server and web-app phase, whose first item is auto mode (product-parity/D21), R43 and R49 to the server and web-app phase, and R47, R48, R57 and R61 to after the first release.
- 21 builds ReportFindings only. It still covers R50, because f01-cli-and-print/09, a ticket of another spec, delivered the StructuredOutput tool.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan. R55 and R56 are withdrawn and covered by no ticket.

## Out of scope

- The permission rules, their sources, their lint warnings and the added directories: F09.
- The Agent tool, sub-agent types, the task tools and background Tasks: F12.
- The Skill tool: F10. A tool server's own tools and the tool-server resource and refresh tools: F11.
- The tools of background tasks, scheduling, worktrees, teams and workflows: F12. The tools of the vendor's hosted services: F14.
- `/rewind` and the restore of files and conversation: F06.
