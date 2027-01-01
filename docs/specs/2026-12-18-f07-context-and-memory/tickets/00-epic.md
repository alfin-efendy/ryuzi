---
id: f07-context-and-memory/00
type: epic
title: "Cut the open work of F07 context and memory into tickets"
status: in-progress
approved: "2026-12-25 by alfin-efendy (delegated to the orchestrator: R35 per renderer and tickets 35 to 38, 2026-12-25)"
approved_digest: "sha256:294446c6727740bb6446a889ff353502b34d2ed12b56b47898fd88cc8c89185e"
spec: docs/specs/2026-12-18-f07-context-and-memory/spec.md
spec_digest: "sha256:ac7d0a6c0f1ab10541405d73b00880d23b5d81f94bea191e64f9f6ff0ad88076"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F07 context and memory into tickets

## Outcome

A developer finds, for each open requirement of F07, one ticket that builds it, and for each delivered requirement the record that it is done. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f07-context-and-memory Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` requirement its state, proof or gap, and ticket (ticket 01 for a delivered row, the ticket of the ledger's cell for an open one).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- The file names of the reference map to Ryuzi's names by ADR 0026: `CLAUDE.md` to `AGENTS.md`, `.claude/CLAUDE.md` to `.ryuzi/AGENTS.md`, `CLAUDE.local.md` to `AGENTS.local.md`, `.claude/rules/` to `.ryuzi/rules/`, the profile's `CLAUDE.md` to `~/.ryuzi/AGENTS.md`, `CLAUDE_CODE_DISABLE_CLAUDE_MDS` to `RYUZI_DISABLE_AGENTS_MDS` and `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD` to `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD`. The approval flags map by ADR 0043 to `hasAgentsMdExternalIncludesApproved` and `hasAgentsMdExternalIncludesWarningShown`.
- The import depth is 4: the file at depth 5 is not loaded (`tests/fixtures/context/imports-and-rules-print.json`).
- The system field has 3 blocks: no cache marker on the first, an ephemeral marker on the second and the third (ADR 0044).

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 The external-imports dialog matches its remaining recorded cases | story | none | M | low | review |
| 1 | 03 Child instruction files follow Edit and Write and not Grep and Glob | story | none | M | low | review |
| 1 | 04 --instruction-dirs loads the instruction files of the directories it names | story | none | S | low | review |
| 1 | 05 claudeMdExcludes leaves out the instruction files it matches | story | none | S | low | review |
| 1 | 06 The managed claudeMd setting adds organization instructions | story | none | M | low | review |
| 1 | 07 Instruction files over the size limits raise a warning | story | none | S | low | review |
| 1 | 08 System prompt file inputs match their recording | story | none | S | low | review |
| 1 | 13 A Session reopened in another directory gets an environment update | story | none | S | low | review |
| 1 | 15 File mentions follow the recorded limits, ranges and replay | story | none | M | low | review |
| 1 | 16 The file-mention and attachment switches turn the attachments off | story | none | S | low | review |
| 1 | 17 The token usage switch adds a token usage attachment | story | none | S | low | review |
| 1 | 18 Cache markers follow the recorded tool loop and empty records | story | none | M | medium | review |
| 1 | 21 The Model change notice after a resume matches its recording | story | none | S | low | review |
| 1 | 22 The Memory panel matches its empty-workspace recording | story | none | S | low | review |
| 1 | 23 /compact reports too little conversation and a failed summary as recorded | story | none | S | low | review |
| 1 | 24 The conversation compacts itself when the context fills | story | none | M | medium | review |
| 1 | 28 /init writes an instruction file after analysing the codebase | story | none | M | low | review |
| 1 | 32 Hold the deferred rows of context and memory | story | none | M | low | review |
| 1 | 35 The classic renderer replaces the compacted Turns with the recorded lines | story | none | M | medium | review |
| 1 | 39 Automatic compaction starts where the reference starts it | story | none | M | medium | review |
| 2 | 09 --exclude-dynamic-system-prompt-sections moves the per-machine sections | story | 08 | S | low | review |
| 2 | 14 A folder granted at a permission prompt reaches the next request | story | 13 | S | low | review |
| 2 | 19 The prompt caching switches remove every cache marker | story | 18 | S | low | review |
| 2 | 25 /autocompact and --autocompact set how full the context gets | story | 24 | S | low | review |
| 2 | 29 Enter on a Memory panel row opens the file in the editor | story | 22 | M | low | review |
| 2 | 33 A Turn recovers when the Provider refuses an oversized prompt | story | 24 | M | medium | review |
| 2 | 34 The shell shows how much context remains before automatic compaction | story | 24, 39 | S | low | review |
| 2 | 36 An automatic compaction leaves the recorded screen | story | 35 | S | low | review |
| 2 | 37 A reopened Session starts at its last compaction as recorded | story | 35 | M | medium | review |
| 2 | 38 The detailed transcript shows a compacted conversation as recorded | story | 35 | S | low | review |
| 3 | 10 --system-prompt-snapshot reuses one system prompt for a conversation | story | 09 | M | medium | review |
| 3 | 20 The prompt cache lifetime follows its settings, variables and account | story | 19 | S | low | review |
| 3 | 30 Auto memory reads and saves the project memory folder | story | 29 | M | medium | review |
| 4 | 11 --append-subagent-system-prompt appends text to every sub-agent's prompt | story | 10 | S | low | review |
| 4 | 26 An idle or expired Session compacts before its next message | story | 20, 24 | M | low | review |
| 4 | 31 autoDreamEnabled consolidates saved memories in the background | story | 30 | M | medium | review |
| 5 | 12 includeGitInstructions switches the built-in git instructions | story | 11 | S | low | review |

5 waves; at most 21 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 01 |
| R2 | 01 |
| R3 | 01 |
| R4 | 02 |
| R5 | 03 |
| R6 | 01 |
| R7 | 04 |
| R8 | 05 |
| R9 | 06 |
| R10 | 07 |
| R11 | 01 |
| R12 | 01 |
| R13 | 01 |
| R14 | 01 |
| R15 | 08 |
| R16 | 09 |
| R17 | 10 |
| R18 | 11 |
| R19 | 12 |
| R20 | 01 |
| R21 | 01 |
| R22 | 13 |
| R23 | 01 |
| R24 | 01 |
| R25 | 15 |
| R26 | 16 |
| R27 | 17 |
| R28 | 18 |
| R29 | 19 |
| R30 | 20 |
| R31 | 21 |
| R32 | 22, 30 |
| R33 | 29 |
| R34 | 01 |
| R35 | 01, 35, 37, 38 |
| R36 | 23 |
| R37 | 24, 33, 34, 36, 39 |
| R38 | 25 |
| R39 | 26 |
| R41 | 32 |
| R42 | 30 |
| R44 | 31 |
| R45 | 32 |
| R46 | 28 |
| R48 | 14 |
| R49 | 12 |
| R50 | 13 |
| R51 | 08 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The tickets whose first criterion records the reference (04 to 12, 16, 17, 20, 23 to 31) need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- 09, 10, 11 and 12 all change the one system prompt builder, and 13 and 14 the one environment update builder. They share no interface, but each changes the same builder, so 10 waits for 09, 11 for 10 and 12 for 11, and 14 waits for 13, which builds the update that 14 marks.
- 18, 19 and 20 share the cache marker code and form a chain, because each changes what the one before it placed.
- 24 changes the Turn loop and 10 the stored Session; both are risk medium, as is 18. 25 and 26 wait for 24, which builds the summary trigger they use. 27 is cancelled, because its requirement R40 is withdrawn (f07 D16).
- 29, 30 and 31 are ready: the owner's ruling of 2026-12-18 (ADR 0077) has editing, auto memory and consolidation built as the comparator builds them. 29 waits for the Memory panel of 22, 30 for 29, and 31 for 30, because each changes the panel's rows or its Enter handling. 22 leaves R32 `partial`, with the `Auto-memory` row and the `Open auto-memory folder` row as its gap and ticket 30 in its ticket cell. 30 adds the two rows and sets R32 `delivered`, naming itself in the ticket cell. The documentation link stays omitted through `Deviates: ADR 0055` on R32 in the spec (D14), not through a ledger gap.
- 29 and 30 leave the Notepad fallback and the file manager unrun in tests, because a test opens no window; unit tests pin the commands Ryuzi builds.
- 31 records the comparator with its vendor flag seeded as available (spec D15). If the seeded flag has no effect offline, 31 stops after its recording attempt and goes back to the orchestrator. 31 is risk medium because it starts a background request, and 30 because it changes the instruction loader and the system prompt builder, which 09 to 12 also change.
- 32 stays draft: R41 and R45 are deferred to the server and web-app phase, and the hosts spec does not exist yet.
- 06 needs the place where managed settings are read, which F09 owns; its hint says to use F09's loader, and the implementer reports how the file was found.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan. 04 to 07 are four tickets, because each key or option has its own recording. 02 leaves out the line that replaces the security link, which stays under ADR 0043. 30 waits for 29 although they share no area, because both change the panel's Enter handling. 30 also covers R32, because it adds the two rows that R32's gap names.

## Out of scope

- The tools that read and search files and their results (F08), the mention selector (F03), settings sources and managed policy (F09), and Session persistence, resume and rewind (F06).
- Any further change of ADR 0055 beyond ADR 0077; the owner decides it.
