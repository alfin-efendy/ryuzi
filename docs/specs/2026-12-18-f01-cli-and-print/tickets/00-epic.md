---
id: f01-cli-and-print/00
type: epic
title: "Cut the open work of F01 CLI and print into tickets"
status: in-progress
approved: "2026-12-20 by alfin-efendy (delegated to the orchestrator: the spec's wording after the final review, R26, R38, D39, D40; the tickets are unchanged)"
approved_digest: "sha256:8b8f337fb64d96a4c2e85b9212f07af905c4a2cb52f51a3c0aa6a5f989e53fb0"
spec: docs/specs/2026-12-18-f01-cli-and-print/spec.md
spec_digest: "sha256:1b48e8f1f81767082b02ea02f741d085e1146c06639a1356cadf7544faff3ee8"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F01 CLI and print into tickets

## Outcome

A script author finds, for each open requirement of F01, one ticket that builds it, and for each delivered requirement the record that it is done. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f01-cli-and-print Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` requirement its state, proof or gap, and ticket (ticket 01 for a delivered row, the ticket of the ledger's cell for an open one).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- The root help's recorded facts: 315 LF-terminated lines piped at 80 columns, 66 option signatures and 19 command signatures (`tests/fixtures/cli/root-help.json`).
- The json result has 26 top-level keys in a fixed order (`tests/fixtures/print/json-result.json`).

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 Parser shapes match their recorded fixtures | story | none | M | low | review |
| 1 | 03 The root treats help as a prompt | story | none | S | low | review |
| 1 | 04 The version line keeps the commit of the build | story | none | M | low | review |
| 1 | 05 Print input checks and the stdin limit match their fixtures | story | none | S | low | review |
| 1 | 07 The temporary-root tests pass beside a Session lock file | task | none | XS | low | review |
| 1 | 08 Result and stream-json input records match their fixtures | story | none | S | low | review |
| 1 | 09 Print validates the final reply against --json-schema | story | none | M | medium | review |
| 1 | 10 Print writes stream_event records for partial messages | story | none | M | medium | review |
| 1 | 11 Print re-emits user records with --replay-user-messages | story | none | S | low | review |
| 1 | 12 Print forwards a sub-agent's text with --forward-subagent-text | story | none | S | low | review |
| 1 | 13 Print writes the Stop hook summary and compares the tool heartbeat | story | none | S | low | review |
| 1 | 14 Print writes api_error and rate_limit_event records | story | none | M | low | review |
| 1 | 16 Print writes the model change records | story | none | S | low | review |
| 1 | 17 Print writes the remaining task records | story | none | M | medium | review |
| 1 | 18 Print reports a denial without an interactive retry notice | story | none | S | low | review |
| 1 | 19 Print writes the user summary after a successful compaction | story | none | M | medium | review |
| 1 | 21 Print writes the Session state records | story | none | M | medium | review |
| 1 | 22 Print reports local plugin startup in stream-json | story | none | M | medium | review |
| 1 | 23 Print writes the prompt suggestion, summary and host records | story | none | M | low | review |
| 1 | 24 Print writes debug logs and debug lines on stderr | story | none | M | low | review |
| 1 | 26 Write the hosted and remote records | story | none | M | low | review |
| 2 | 06 Print reads odd and held stdin as recorded | story | 05 | M | low | review |
| 2 | 15 Print writes the status and notification records | story | 10 | S | low | review |
| 2 | 25 The debug command turns on debug logging for the Session | story | 24 | S | low | review |
| 2 | 27 Print writes ui_invalidate first in simple mode | story | 22 | S | medium | review |

2 waves; at most 22 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 01 |
| R2 | 01 |
| R3 | 03 |
| R4 | 02 |
| R5 | 04 |
| R6 | 01 |
| R7 | 01 |
| R8 | 02 |
| R9 | 02 |
| R10 | 01 |
| R11 | 01 |
| R12 | 01 |
| R13 | 05 |
| R14 | 05 |
| R15 | 06 |
| R16 | 06 |
| R17 | 07 |
| R18 | 01 |
| R19 | 01 |
| R20 | 01 |
| R21 | 08 |
| R22 | 09 |
| R23 | 08 |
| R24 | 10 |
| R25 | 11 |
| R26 | 13 |
| R27 | 12 |
| R28 | 01 |
| R29 | 14 |
| R30 | 01 |
| R31 | 15 |
| R32 | 17 |
| R33 | 18 |
| R34 | 16 |
| R35 | 19 |
| R36 | 01 |
| R37 | 21 |
| R38 | 22, 27 |
| R39 | 26 |
| R40 | 13 |
| R41 | 14 |
| R42 | 26 |
| R43 | 23 |
| R44 | 23 |
| R45 | 24 |
| R46 | 24 |
| R47 | 25 |
| R48 | 01 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The tickets that add record kinds (10 to 23) all change the one stream-json record writer. They have no edges, because each adds its own kind beside the others and a merge conflict is a few lines. Agent's call: the owner may chain them in number order instead.
- The tickets whose first criterion records the reference (03, 09, 11 to 23, 24, 25) need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- 09, 10, 17, 21 and 22 are risk medium: each changes a record or result that other tickets of the family also write.
- The set has 25 tickets to build, of which wave 1 holds 24, because only 25 has an edge; the plan's "at most 25" counts the whole set. The owner caps how many run at once by how many changes they can review. Agent's call: start with 02 to 08, which need no recording of the reference.
- 25 waits for 24, because `/debug` turns on the debug log writer that 24 builds.
- 26 stays draft: R39 and R42 are deferred to the server and web-app phase, and the hosts spec does not exist yet.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan. 02 groups R4, R8 and R9, because all three compare recorded parser shapes. 05 and 06 stay apart, because 05 checks input before it is sent and 06 reads odd bytes.

## Out of scope

- The effect of the options F01 only parses (R9): their families own them.
- The control protocol and its subtypes: F11.
- Install, update, the diagnosis command and the other F15 subcommands, even where the survey listed them beside F01.
- Ryuzi-only commands and options (`ryuzi usage`, `ryuzi combo`, `--account`, `--yolo`): their families own them.
