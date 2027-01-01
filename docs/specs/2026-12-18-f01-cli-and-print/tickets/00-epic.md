---
id: f01-cli-and-print/00
type: epic
title: "Cut the open work of F01 CLI and print into tickets"
status: in-progress
approved: "2027-01-01 by alfin-efendy"
approved_digest: "sha256:b80dfa06c29e01b6ea37478a1c38623daac2ed20cdb42b688d9456a256ac93a4"
spec: docs/specs/2026-12-18-f01-cli-and-print/spec.md
spec_digest: "sha256:fd1cd8be2b134a1cc178220fa0ece670e4e814f5eb594e6efbdb87067f1c6315"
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
| 1 | 28 Print mode answers a built-in command and sends nothing | story | none | M | medium | review |
| 1 | 31 The result of a print run holds the whole answer | story | none | M | medium | review |
| 1 | 32 Structured output holds beside an agent's tool list and background work | story | none | S | low | review |
| 1 | 33 Pipes without a writer, empty records, ~ and short temp paths follow 2.1.358 | story | none | M | low | review |
| 1 | 34 A change of the subscription limit writes rate_limit_event | story | none | S | low | review |
| 1 | 35 Denials by rule, hook and mode and a hook's progress are compared in stream-json | story | none | M | low | review |
| 1 | 36 Changed commands, sub-agents' commands and held peer messages write their records | story | none | M | low | review |
| 1 | 37 Recalled memories write memory_recall in stream-json | story | none | S | low | review |
| 1 | 38 A prompt argument starts the shell with that prompt | story | none | M | medium | review |
| 1 | 40 The records that tickets of other families cause are compared in stream-json | task | none | S | low | review |
| 2 | 06 Print reads odd and held stdin as recorded | story | 05 | M | low | review |
| 2 | 15 Print writes the status and notification records | story | 10 | S | low | review |
| 2 | 25 The debug command turns on debug logging for the Session | story | 24 | S | low | review |
| 2 | 27 Print writes ui_invalidate first in simple mode | story | 22 | S | medium | review |
| 2 | 29 Print mode runs the built-in commands that only tell something | story | 28 | S | low | review |
| 2 | 30 Print mode runs /compact on a Session | story | 28 | M | medium | review |
| 2 | 39 Without a terminal for its output a run is print mode, also without -p | story | 38 | S | low | review |
| 2 | 41 Print mode runs the built-in commands that change the Session | story | 28 | M | medium | review |

2 waves; at most 32 tickets to build at the same time.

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
| R16 | 06, 33 |
| R17 | 07, 33 |
| R18 | 01 |
| R19 | 01, 31 |
| R20 | 01 |
| R21 | 08, 40 |
| R22 | 09, 32 |
| R23 | 08, 33 |
| R24 | 10 |
| R25 | 11 |
| R26 | 13, 35 |
| R27 | 12 |
| R28 | 01 |
| R29 | 14 |
| R30 | 01 |
| R31 | 15, 30 |
| R32 | 17, 36 |
| R33 | 18, 35 |
| R34 | 16, 40 |
| R35 | 19, 30, 37 |
| R36 | 01 |
| R37 | 21, 28, 29, 36, 41 |
| R38 | 22, 27, 36 |
| R39 | 26 |
| R40 | 13 |
| R41 | 14, 34 |
| R42 | 26 |
| R43 | 23, 40 |
| R44 | 23, 40 |
| R45 | 24, 33 |
| R46 | 24 |
| R47 | 25 |
| R48 | 01 |
| R52 | 28, 29, 30, 41 |
| R53 | 38 |
| R54 | 39 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The tickets that add record kinds (10 to 23) all change the one stream-json record writer. They have no edges, because each adds its own kind beside the others and a merge conflict is a few lines. Agent's call: the owner may chain them in number order instead.
- The tickets whose first criterion records the reference (03, 09, 11 to 23, 24, 25) need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- 09, 10, 17, 21 and 22 are risk medium: each changes a record or result that other tickets of the family also write.
- The owner caps how many tickets run at once by how many changes they can review.
- Tickets 28 to 37 build the gaps that 01 to 27 left and the changes of the reference up to 2.1.358. 28 comes first of them: 29, 30 and 41 need its command table. 31 and 32 change the result object, and 35 and 36 only add records. All but 34 start with a recording of 2.1.358. 37 is a draft until f07-context-and-memory/30 and f07-context-and-memory/41 are done.
- 38 and 39 take a launch without `-p`: a prompt argument in the shell, and print mode when the output is no terminal. Agent's call: build 38 first of all open tickets, because `ryuzi "<prompt>"` is the first form that the help names and it ends in an error today. 39 needs its parse. 40 is a draft that compares the records which tickets of F04, F05, F06, F10 and F11 cause, once those are done.
- 25 waits for 24, because `/debug` turns on the debug log writer that 24 builds.
- 26 stays draft: R39 and R42 are deferred to the server and web-app phase, and the hosts spec does not exist yet.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan. 02 groups R4, R8 and R9, because all three compare recorded parser shapes. 05 and 06 stay apart, because 05 checks input before it is sent and 06 reads odd bytes.

## Out of scope

- The effect of the options F01 only parses (R9): their families own them.
- The control protocol and its subtypes: F11.
- Install, update, the diagnosis command and the other F15 subcommands, even where the survey listed them beside F01.
- Ryuzi-only commands and options (`ryuzi usage`, `ryuzi combo`, `--account`, `--yolo`): their families own them.
