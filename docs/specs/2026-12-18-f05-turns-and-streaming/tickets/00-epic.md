---
id: f05-turns-and-streaming/00
type: epic
title: "Cut the open work of F05 Turns and streaming into tickets"
status: approved
approved: "2027-01-01 by alfin-efendy"
approved_digest: "sha256:30f26d9f04a5b04357de328635ebc4092c1c6ee35f58c57202f8a0179e478a83"
spec: docs/specs/2026-12-18-f05-turns-and-streaming/spec.md
spec_digest: "sha256:5009f67b0c76faadcc8b5915931bf72e87e843f76a848bd90be754aaaa234b4c"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F05 Turns and streaming into tickets

## Outcome

A script author finds, for each open requirement of F05, one ticket that builds it, and for each delivered requirement the record that it is done. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f05-turns-and-streaming Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` requirement its state, proof or gap, and ticket (ticket 01 for a delivered row, the ticket of the ledger's cell for an open one).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- The backoff rule: min(500·2^(n−1), 32000) ms plus 0–25 %, at most 10 retries (`tests/fixtures/print/retry-before-stream.json`, ADR 0009).
- Every retry and every fallback request goes to the Turn's destination or to the fallback Model the user named; nothing reroutes to another Provider (ADR 0001, ADR 0009).

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 The spinner row and the completion row match their fixtures and showTurnDuration | story | none | M | low | review |
| 1 | 04 Thinking display options choose how thinking content appears | story | none | S | low | review |
| 1 | 05 CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING sets how tool input streams | story | none | S | low | review |
| 1 | 06 The no-visible-output and output-limit follow-ups match their fixtures | story | none | M | low | review |
| 1 | 09 A damaged stream fails the request and API_TIMEOUT_MS sets the request timeout | story | none | M | medium | review |
| 1 | 10 A stalled stream shows the stall row and the idle limits are read | story | none | M | medium | review |
| 1 | 11 Print interrupts before the first event, in a retry wait and in a tool call match their fixtures | story | none | M | low | review |
| 1 | 12 Esc during a stream and before the first delta match their fixtures | story | none | M | medium | review |
| 1 | 13 Esc during a running tool ends it and tells the Model that it had started | story | none | M | medium | review |
| 1 | 14 Queued prompts match their fixtures | story | none | M | low | review |
| 1 | 15 /btw asks a side question while a Turn runs | story | none | M | medium | review |
| 1 | 16 retry-after, x-should-retry and the overload rule match their fixtures | story | none | M | medium | review |
| 1 | 17 The interactive retry row and the limit labels match their fixtures | story | none | M | medium | review |
| 1 | 18 The print retry notice and the error placeholder match their fixtures | story | none | M | low | review |
| 1 | 19 A refused request is sent again without its optional features | story | none | M | medium | review |
| 1 | 22 The silent-turn reminder follows the recorded count and variables | story | none | S | low | review |
| 1 | 24 The max-turns stream and CLAUDE_CODE_MAX_TURNS match the reference | story | none | S | low | review |
| 1 | 25 --task-budget sends the API-side task budget | story | none | S | low | review |
| 1 | 27 Prompt suggestions follow --prompt-suggestions and its setting | story | none | M | medium | review |
| 1 | 28 /goal sets a goal that is checked before a Turn stops | story | none | M | medium | review |
| 1 | 29 A reply cut at the output limit goes on by itself | story | none | M | medium | review |
| 1 | 32 A Model that takes no pictures answers without them | story | none | S | medium | review |
| 2 | 07 Stream endings around message_delta match their fixtures | story | 02 | M | low | review |
| 2 | 08 The non-streaming request after stream cuts matches its fixtures | story | 09 | M | medium | review |
| 2 | 20 The retry variables and the retry watchdog set the retries and the waits | story | 16 | M | medium | review |
| 2 | 21 Failed-Turn results and usage results match their fixtures | story | 19 | M | medium | review |
| 2 | 30 The side question panel copies, forks, clears and browses | story | 15 | S | low | review |
| 2 | 31 A list of fallback Models, also for a Model that is not available | story | 16 | M | medium | review |
| 3 | 23 The fallback variables and refused replies match the reference | story | 16, 31 | M | medium | review |

3 waves; at most 23 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 01 |
| R2 | 02 |
| R3 | 01 |
| R5 | 04 |
| R6 | 05 |
| R7 | 06 |
| R8 | 06, 29 |
| R9 | 07 |
| R10 | 01 |
| R11 | 08 |
| R12 | 09 |
| R13 | 10 |
| R14 | 09 |
| R15 | 01 |
| R16 | 11 |
| R17 | 12, 14 |
| R18 | 12 |
| R19 | 13 |
| R20 | 14 |
| R21 | 15, 30 |
| R22 | 01 |
| R23 | 16 |
| R24 | 16 |
| R25 | 17 |
| R26 | 18 |
| R27 | 17 |
| R28 | 18 |
| R29 | 19, 32 |
| R30 | 20 |
| R31 | 20 |
| R32 | 21 |
| R33 | 21 |
| R34 | 01 |
| R35 | 22 |
| R36 | 23, 31 |
| R37 | 23 |
| R38 | 24 |
| R39 | 01 |
| R40 | 25 |
| R42 | 27 |
| R43 | 28 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The tickets share the Turn code, the retry engine and the request builder, but each owns its own behaviour, and a merge conflict is a few lines. Agent's call: only the edges that carry a shared test or rule are stored (07 after 02, 08 after 09, 20 and 31 after 16, 21 after 19, 23 after 31, 30 after 15); the owner may chain more in number order.
- The tickets that record the reference (02, 04 to 06, 08 to 10, 12 to 15, 17 to 20, 22, 23, 25 and 27 to 32) need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- 08, 09, 10, 12, 13, 15, 16, 17, 19, 20, 21, 23, 27, 28, 29, 31 and 32 are risk medium: each changes a request, a retry rule or the Turn's end, which other tickets of the family also touch.
- Most tickets have no edge. The owner caps how many run at once by how many changes they can review. Agent's call: start with 29 and 31, which close the two gaps that a user meets in daily work (a long answer that stops, a Model that is not available), then 11, 16, 22 and 24, which compare recordings that exist and change little code.
- 14 and 17 pin rows that were recorded with telemetry off. The vendor calls both faults of that state, so each ticket records them again on 2.1.358 first.
- 17's timing test fails under load today; its fourth criterion asks for a stable test.
- No requirement of F05 is deferred, and no ticket is a draft. 19 drops only what Ryuzi's own request holds (spec D17), and 21 waits for it. R44 is withdrawn (spec D9) and is covered by no ticket.
- Agent's calls: 02 and 07 are ordered because both compare `tests/fixtures/terminal/interactive-stream-endings-120x40.json`. 16, 20, 31 and 23 are ordered because all four change `crates/ryuzi-engine/src/domain/retry.rs`. The rows are grouped by the code they change, not by the order of the spec.

## Out of scope

- The shapes of the records a Turn writes: F01.
- Effort, the effort cap, fast mode and Model selection: F04.
- Drawing a reply on the screen, the spinner's look and the keys: F02.
- The tools a Turn runs and their permission prompts: F08. Sub-agents and background work: F12.
- Session records, resume and titles: F06.
