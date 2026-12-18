---
id: f08-actions-and-tools/00
type: epic
title: "Cut the open work of F08 Actions and tools into tickets"
status: approved
approved: "2026-12-18 by alfin-efendy (path-only change under D45)"
approved_digest: "sha256:12ace9fccbadd26511c6df11da914f097806d40f045996806e709c9c526f3cd1"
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
| 1 | 02 Bash timeouts, background moves and the output limit follow the reference | story | none | M | medium | review |
| 1 | 03 The Bash shell and the removal prompt follow their variables | story | none | M | medium | review |
| 1 | 04 The Bash file diff and /diff show what the reference shows | story | none | M | medium | review |
| 1 | 05 Read takes pages and follows the read limit variables | story | none | M | low | review |
| 1 | 06 Glob and Grep follow their variables | story | none | M | low | review |
| 1 | 07 WebFetch and WebSearch follow their variables | story | none | S | low | review |
| 1 | 08 AskUserQuestion matches its recordings and its timeout | story | none | M | low | review |
| 1 | 09 ToolSearch follows the tool search variables | story | none | S | low | review |
| 1 | 10 --tools sets the tool set and read-only calls run together | story | none | M | medium | review |
| 1 | 11 The PowerShell tool runs under its gate | story | none | M | medium | review |
| 1 | 12 The LSP tool answers once a language server has connected | story | none | M | medium | review |
| 1 | 13 TodoWrite replaces the checklist where its gates allow | story | none | M | medium | review |
| 1 | 14 Plan mode matches its recordings, plan files and options | story | none | M | medium | review |
| 1 | 15 Bypass variables, --inherit-permission-mode and --permission-prompt-tool act as recorded | story | none | M | medium | review |
| 1 | 16 The mode cycle and the Bash, file and web prompts match their recordings | story | none | M | low | review |
| 1 | 17 Pending prompts, sub-agent calls and the waiting notice match the reference | story | none | M | medium | review |
| 1 | 18 File checkpoints follow their settings and variables | story | none | S | low | review |
| 1 | 21 The StructuredOutput and ReportFindings tools are offered and answer as recorded | story | none | M | low | review |
| 1 | 22 SendUserMessage and SendUserFile deliver in brief mode | story | none | M | medium | review |
| 1 | 23 The REPL tool runs JavaScript in REPL mode | story | none | M | medium | review |
| 1 | 24 The Monitor command prompt matches its recording | story | none | S | low | review |
| 1 | 25 Hold the deferred rows of actions and tools | story | none | M | low | review |
| 2 | 19 Bash and PowerShell commands run sandboxed | story | 11 | M | medium | review |
| 3 | 20 /sandbox and the sandbox subcommands act as recorded | story | 19 | M | medium | review |

3 waves; at most 23 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 01 |
| R2 | 02 |
| R3 | 02 |
| R4 | 02 |
| R5 | 03 |
| R6 | 04 |
| R7 | 03 |
| R8 | 01 |
| R9 | 25 |
| R10 | 11 |
| R11 | 05 |
| R12 | 01 |
| R13 | 01 |
| R14 | 06 |
| R15 | 06 |
| R16 | 01 |
| R17 | 12 |
| R18 | 07 |
| R19 | 07 |
| R20 | 08 |
| R21 | 13 |
| R22 | 09 |
| R23 | 10 |
| R24 | 10 |
| R25 | 01 |
| R26 | 14 |
| R27 | 14 |
| R28 | 14 |
| R29 | 01 |
| R30 | 15 |
| R31 | 16 |
| R32 | 25 |
| R33 | 15 |
| R34 | 15 |
| R35 | 16 |
| R36 | 16 |
| R37 | 16 |
| R38 | 17 |
| R39 | 01 |
| R40 | 01 |
| R41 | 17 |
| R42 | 17 |
| R43 | 25 |
| R44 | 04 |
| R45 | 18 |
| R46 | 19 |
| R47 | 20 |
| R48 | 20 |
| R49 | 25 |
| R50 | 21 |
| R51 | 21 |
| R52 | 22 |
| R53 | 23 |
| R54 | 24 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The tickets share the tool registry, the permission layer and the launch parser, so most have no edges: each changes its own rows and a merge conflict is a few lines. Agent's call: the owner may chain them in number order instead.
- 19 waits for 11, because the sandbox applies to PowerShell commands as well as Bash commands. 20 waits for 19, because `/sandbox` shows the posture that 19 builds.
- The tickets whose first criterion records the reference need the pinned reference build and the measuring rules of `AGENTS.md`. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- 02, 03, 04, 10, 11, 12, 13, 14, 15, 17, 19, 20, 22 and 23 are risk medium: each changes a decision, a launch path or a request that other tickets also touch.
- 24 stays draft until F12 builds the Monitor tool. 25 stays draft: R9 is deferred to the further platforms phase, R32 to the server and web-app phase, whose first item is auto mode (product-parity/D21), and R43 and R49 to the server and web-app phase.
- 21 builds the tool that `--json-schema` returns through; the validation and the retries are f01/09, so the two tickets are built side by side or in either order.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan. R55 is withdrawn and covered by no ticket.

## Out of scope

- The permission rules, their sources, their lint warnings and the added directories: F09.
- The Agent tool, sub-agent types, the task tools and background Tasks: F12.
- The Skill tool: F10. A tool server's own tools and the tool-server resource and refresh tools: F11.
- The tools of background tasks, scheduling, worktrees, teams and workflows: F12. The tools of the vendor's hosted services: F14.
- `/rewind` and the restore of files and conversation: F06.
