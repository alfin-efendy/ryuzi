---
id: f06-sessions-and-history/00
type: epic
title: "Cut the open work of F06 Sessions and history into tickets"
status: in-progress
approved: "2027-01-01 by alfin-efendy"
approved_digest: "sha256:6f7ef7975a5594ca3894cfa35d45b15968e711918e76fc39e33a69bde1bdd5c3"
spec: docs/specs/2026-12-18-f06-sessions-and-history/spec.md
spec_digest: "sha256:88dbb70d2db5e9756c17f1199a18eaa0ec53e48e31e6d11ec97f9e0b9eb48d2b"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F06 Sessions and history into tickets

## Outcome

A returning user finds, for each open requirement of F06, one ticket that builds it, and for each delivered requirement the record that it is done. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f06-sessions-and-history Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` requirement its state, proof or gap, and ticket (ticket 01 for a delivered row, the ticket of the ledger's cell for an open one).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- Ryuzi keeps its own journal and does not copy the reference's record format, except a fork's ancestry (ADR 0010, ADR 0027). The record lists of the fixtures under `tests/fixtures/sessions/` are the reference for what a Session holds and how it is chained.

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 Print journal layouts and torn records match their fixtures | story | none | M | low | review |
| 1 | 03 The shell continues and resumes as the reference does | story | none | M | medium | review |
| 1 | 04 Session ID and no-persistence refusals match their fixtures | story | none | S | low | review |
| 1 | 05 The picker shows and renames the titles the reference shows | story | none | M | medium | review |
| 1 | 07 Reopen after an Esc interrupt or a refused call, and keep a refused prompt | story | none | M | medium | review |
| 1 | 09 Name a Session with --name, /rename and /clear <name> | story | none | M | medium | review |
| 1 | 10 The export dialog matches its recordings | story | none | S | low | review |
| 1 | 11 /branch and /fork do what the reference does | story | none | M | medium | review |
| 1 | 12 The rewind menu takes its digits, and typed text closes it | story | none | S | low | review |
| 1 | 13 --rewind-files and --resume-session-at act on a Session | story | none | M | medium | review |
| 1 | 14 Automatic cleanup deletes old transcripts | story | none | M | medium | review |
| 1 | 15 Prompt history and the child Session marker | story | none | M | low | review |
| 1 | 16 /recap and the away recap | story | none | M | medium | review |
| 1 | 17 A restarted worker resumes its interrupted Turn | story | none | M | medium | review |
| 1 | 18 --from-pr and --session-mirror | story | none | M | medium | review |
| 1 | 19 The task list after a reopen, in a second Session and after /clear | story | none | S | medium | review |
| 1 | 20 Hold the deferred rows of sessions and history | story | none | M | low | review |
| 1 | 21 The shell restores the recorded mode after a print Turn or plan dialog | story | none | M | high | review |
| 1 | 22 /insights writes a report of the project's Sessions | story | none | M | medium | review |
| 1 | 23 A rewind keeps the mode, stops removed work and names a missing backup | story | none | M | high | review |
| 1 | 24 A Session that cannot be saved says so and goes on | story | none | M | high | review |
| 1 | 25 --resume and /resume take a title or a search text | story | none | M | medium | review |
| 1 | 26 A reopened Session keeps its name, its history and what it has read | story | none | M | medium | review |
| 1 | 27 A title is asked for a command's prompt and kept at an exit | story | none | S | low | review |
| 1 | 28 The rewind menu offers the conversation alone when file checkpointing is off | story | none | S | low | review |
| 2 | 06 A reopened Session reports its running model usage and reopens a shell Session in print | story | 05 | M | medium | review |
| 2 | 08 The exit hint matches the reference after every launch | story | 03, 09 | S | low | review |

2 waves; at most 26 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 02, 24 |
| R2 | 03, 25, 26 |
| R3 | 03, 25, 26 |
| R4 | 05, 25, 26 |
| R5 | 01 |
| R6 | 04 |
| R7 | 04 |
| R8 | 01 |
| R9 | 02 |
| R10 | 03 |
| R11 | 06 |
| R12 | 07 |
| R13 | 06 |
| R14 | 07 |
| R15 | 08 |
| R16 | 05, 21, 27 |
| R17 | 09, 26 |
| R18 | 09 |
| R19 | 10 |
| R20 | 11 |
| R21 | 11 |
| R22 | 12, 23 |
| R23 | 28 |
| R24 | 13 |
| R25 | 13 |
| R26 | 14 |
| R27 | 20 |
| R28 | 15 |
| R29 | 15 |
| R30 | 16 |
| R32 | 17 |
| R33 | 20 |
| R35 | 18 |
| R36 | 18 |
| R37 | 20 |
| R38 | 22 |
| R39 | 21 |
| R40 | 19 |
| R43 | 24 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The tickets share the journal, the resume paths and the shell's launch parser, so they have no edges: each changes its own rows and a merge conflict is a few lines. Agent's call: the owner may chain them in number order instead.
- The tickets whose first criterion records the reference need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- 03, 05, 06, 07, 09, 11, 13, 14, 16, 17, 18 and 19 are risk medium: each changes the journal, a launch path or a request that other tickets also touch.
- 23 to 27 follow the move to 2.1.358 (ADR 0103) and what a second reading of 2.1.337 found. They record on 2.1.358, and so does 13. 23 and 24 are risk high: 23 sets the permission mode, and 24 lets a Turn run that the journal cannot hold.
- 12, 23 and 28 all change the rewind panel, 03 and 25 the launch parser, and 09 and 26 the Session's name. None needs what the other makes, so they have no edge; the later one merges.
- 12 is ready. Its part about file checkpointing is 28, which stays draft until f08-actions-and-tools/18 is done.
- 20 stays draft: R27 and R33 are deferred to the server and web-app phase and R37 until after the first release.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan. R31, R34, R41 and R42 are withdrawn and covered by no ticket.

## Out of scope

- The records a Session writes on stdout (F01) and the keys that drive the picker, the selector and the history search (F02).
- Which Model and Provider a reopened Session uses, and the consent before history goes to another Provider (F04).
- The environment message a reopen from another directory adds (F07), and the snapshot switches (F08).
