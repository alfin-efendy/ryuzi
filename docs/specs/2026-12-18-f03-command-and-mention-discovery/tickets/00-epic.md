---
id: f03-command-and-mention-discovery/00
type: epic
title: "Cut the open work of F03 Command and mention discovery into tickets"
status: in-progress
approved: "2026-12-18 by alfin-efendy (delegated to Claude)"
approved_digest: "sha256:c006ba51f6f4b2a2c89d76f2bb1ce24e275aeba17a46a7439237b5bc3b2b3a8a"
spec: docs/specs/2026-12-18-f03-command-and-mention-discovery/spec.md
spec_digest: "sha256:c06a191b416510f2315d7305cdc3f5359c85f4bb10d9eaf578005b966a002a61"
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
| 1 | 11 The @ list's keys, word rule and inserted forms match their recordings | story | none | M | low | review |
| 1 | 12 An approved tool server's prompts are listed and completed as commands | story | none | M | low | review |
| 2 | 13 The fileSuggestion setting replaces the built-in file index | story | 10 | M | low | review |
| 2 | 14 An approved tool server's resources are listed and inserted in the @ list | story | 11, 12 | M | low | review |

2 waves; at most 12 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 02 |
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
| R21 | 10 |
| R22 | 11 |
| R23 | 11 |
| R24 | 11 |
| R25 | 09 |
| R26 | 14 |
| R27 | 13 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The set has 13 tickets to build, of which wave 1 holds 11, because only 13 and 14 have an edge. The owner caps how many run at once by how many changes they can review. Agent's call: start with 04, 06, 07 and 08, which are the smallest.
- The tickets compare many recordings that already exist under `tests/fixtures/discovery/`; 02 to 09 and 11 need no new measuring of the reference. 10, 13 and the unmeasured parts of 05 do, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- 13 waits for 10, because both change the @ file index. 14 waits for 11, because both change the @ list's insertion forms. Agent's call: the other tickets share the test file `apps/cli/tests/terminal_discovery.rs` and merge by a few added cases, so they have no edges.
- 12 and 14 list a tool server's prompts and resources; running a prompt and reading a resource belong to F11 and F07.
- 09 and 05 keep gaps that wait for F12 (built-in agents) and F10 (bundled prompt commands); their ledger rows stay `partial` with only that gap.
- The spec has no deferred requirement, so the set has no draft story. R28 is withdrawn.
- Agent's calls: 02 groups R1 and R2 (menu window), 03 groups R3 to R5 (filter and completion), 05 groups R12 to R14 (contributed commands), 08 groups R18 and R19 (classic lists), 09 groups R20 and R25 (the list's rows), 11 groups R22 to R24 (keys and insertion).

## Out of scope

- The effect of each listed command: the family of its subject.
- What a submitted mention sends: F07.
- Loading skills, plugins and their files, and running a contributed command: F10. Running a tool server prompt or reading a resource: F11.
- The session files and the warm-up marketplace record that the discovery fixtures observe: F06 and F10.
- Ryuzi-only commands (`/connect`, Combos in `/model`): F04.
- The emoji typeahead and `emojiCompletionEnabled`: F02 (D5).
