---
id: f03-command-and-mention-discovery/00
type: epic
title: "Cut the open work of F03 Command and mention discovery into tickets"
status: in-progress
approved: "2027-01-01 by alfin-efendy"
approved_digest: "sha256:dc909d072ae6f9defba07b6760b79c9d9a866dccf743e316bbc895c8a06227cf"
spec: docs/specs/2026-12-18-f03-command-and-mention-discovery/spec.md
spec_digest: "sha256:0c40a548d81e7396600c5699426b8e697788b6d56250a55d934d6d0771411c03"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F03 Command and mention discovery into tickets

## Outcome

A user of the menu and the @ list finds, for each open requirement of F03, one ticket that builds it, and for each delivered requirement the record that it is done. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f03-command-and-mention-discovery Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` requirement its state, proof or gap, and ticket (ticket 01 for a delivered row, the ticket of the ledger's cell for an open one).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- The recorded menu in the default mode holds 79 entries at 120x40: 58 built-in commands, then 21 prompt commands (`tests/fixtures/discovery/slash-menu-120x40.json`).

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 The command menu matches its recorded window, sizes and near misses | story | none | M | low | review |
| 1 | 03 The filter, aliases and argument rows match their recordings | story | none | M | low | review |
| 1 | 04 Unknown command notices and masked arguments match their recordings | story | none | S | low | review |
| 1 | 05 User and project commands match their recordings, clashes and front matter included | story | none | M | low | review |
| 1 | 06 A marketplace plugin's commands, skills and agents are listed as recorded | story | none | S | low | review |
| 1 | 07 The help panel's keys and tabs match their recordings | story | none | M | low | review |
| 1 | 08 The classic lists and the transcript under an open list match their recordings | story | none | M | low | review |
| 1 | 09 The @ list's rows and agent entries match their recordings | story | none | M | low | review |
| 1 | 10 The @ file index reads ignore files and honours respectGitignore | story | none | M | low | review |
| 1 | 12 An approved tool server's prompts are listed and completed as commands | story | none | M | low | review |
| 1 | 15 The @ list offers a file that was made during the Session | story | none | S | low | review |
| 1 | 17 /resume with a text lists the Sessions whose title matches | story | none | S | low | review |
| 1 | 18 Tab completes a command name inside a prompt | story | none | S | low | review |
| 1 | 19 A command takes a quoted or dragged-in path | story | none | S | low | review |
| 1 | 21 A prompt that names an agent tells the Model so | story | none | S | low | review |
| 2 | 11 The @ list's keys, word rule and inserted forms match their recordings | story | 09 | M | low | review |
| 2 | 13 The fileSuggestion setting replaces the built-in file index | story | 10 | M | low | review |
| 2 | 20 A # lists the channels of a connected Slack tool server | story | 12 | S | low | review |
| 3 | 14 An approved tool server's resources are listed and inserted in the @ list | story | 11, 12 | M | low | review |
| 3 | 16 An @ at the start of the draft reaches a teammate | story | 11 | M | medium | review |

3 waves; at most 16 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 02, 05 |
| R2 | 02 |
| R3 | 03 |
| R4 | 03 |
| R5 | 03 |
| R6 | 01 |
| R7 | 04 |
| R8 | 01 |
| R9 | 01 |
| R10 | 01 |
| R11 | 01 |
| R12 | 05 |
| R13 | 05 |
| R14 | 05 |
| R15 | 06 |
| R16 | 12 |
| R17 | 07 |
| R18 | 08 |
| R19 | 08 |
| R20 | 09 |
| R21 | 10, 15 |
| R22 | 11 |
| R23 | 11 |
| R24 | 11 |
| R25 | 09 |
| R26 | 14 |
| R27 | 13 |
| R29 | 16 |
| R30 | 17 |
| R31 | 18 |
| R32 | 19 |
| R33 | 20 |
| R34 | 21 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The owner caps how many tickets run at once by how many changes they can review. Agent's call: start with 06, 08, 09 and 15. 09 and 15 repair what every user of the @ list meets: the built-in agents are missing, and a new file is never offered.
- 15 to 21 build what no row held before and the changes of the reference up to 2.1.358. Each starts with a recording of 2.1.358.
- The tickets compare many recordings that already exist under `tests/fixtures/discovery/`; 02, 04 and 06 to 09 need no new measuring of the reference. 10, 11, 13, one criterion of 03 and parts of 05 do, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- 13 waits for 10, because both change the @ file index. 11 waits for 09, whose rows it compares. 14 and 16 wait for 11, because all three change the @ list's insertion forms. 20 waits for 12, because both change `tools/mcp-peer`. Agent's call: the other tickets share the test file `apps/cli/tests/terminal_discovery.rs` and merge by a few added cases, so they have no edges.
- 12 and 14 list a tool server's prompts and resources; running a prompt and reading a resource belong to F11 and F07.
- The owner ruled on 2027-01-01 which bundled skills Ryuzi ships (ADR 0109): all but `/claude-api`, `/claude-code-docs` and `/explain-usage`. f10-extensions-and-hooks/25 builds the first ones and other tickets of F10 the rest. Until they are done, the rows that compare the whole menu stay `partial` with only that gap.
- The spec has no deferred requirement, so the set has no draft story. R28 is withdrawn.
- Agent's calls: 02 groups R1 and R2 (menu window), 03 groups R3 to R5 (filter and completion), 05 groups R12 to R14 (contributed commands), 08 groups R18 and R19 (classic lists), 09 groups R20 and R25 (the list's rows), 11 groups R22 to R24 (keys and insertion).

## Out of scope

- The effect of each listed command: the family of its subject.
- What a submitted mention sends: F07.
- Loading skills, plugins and their files, and running a contributed command: F10. Running a tool server prompt or reading a resource: F11.
- The session files and the warm-up marketplace record that the discovery fixtures observe: F06 and F10.
- Ryuzi-only commands (`/connect`, Combos in `/model`): F04.
- The emoji typeahead and `emojiCompletionEnabled`: F02 (D5).
