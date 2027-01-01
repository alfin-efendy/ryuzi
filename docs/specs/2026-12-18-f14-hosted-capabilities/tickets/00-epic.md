---
id: f14-hosted-capabilities/00
type: epic
title: "Cut the open work of F14 Hosted capabilities into tickets"
status: approved
approved: "2027-01-01 by alfin-efendy"
approved_digest: "sha256:5374ac579ed9142494fb749ed8277b9b79773770e242d7c6625886d8ddf454ca"
spec: docs/specs/2026-12-18-f14-hosted-capabilities/spec.md
spec_digest: "sha256:341ad7d699c862c3bc7250ebeea76cf95d43604a68b9bda3b2785d1c78fe542f"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F14 Hosted capabilities into tickets

## Outcome

A maintainer finds, for the one open requirement of F14 (the export of OpenTelemetry data), the three tickets that build it, for every deferred requirement a draft story that holds it until Ryuzi's own hosts exist, and for the family's success criteria the record that they hold. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f14-hosted-capabilities Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for the `in` requirement R32 its state, proof or gap, and ticket (ticket 02 in the ledger's cell). Held before the plan (ticket 01).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- A `deferred` row of this family names the root decision it waits on in its capability text: product-parity/D5 (a host or the vendor's services), D10 (organizational policy), D17 (remotely owned Sessions) or D19 (browser, mobile, voice, hosted review, gateway and sharing).

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 Metrics, logs and traces reach the user's own collector | story | none | M | medium | review |
| 1 | 03 Hosted capabilities wait for Ryuzi's own hosts | story | none | M | low | review |
| 1 | 06 Trace what each codename variable switches | task | none | S | low | review |
| 2 | 04 Telemetry events and spans say what the reference says | story | 02 | M | medium | review |
| 2 | 05 The export reaches a collector with headers, certificates and retries | story | 02 | M | medium | review |

2 waves; at most 4 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 03 |
| R2 | 03 |
| R3 | 03 |
| R4 | 03 |
| R5 | 03 |
| R6 | 03 |
| R7 | 03 |
| R8 | 03 |
| R9 | 03 |
| R10 | 03 |
| R11 | 03 |
| R12 | 03 |
| R13 | 03 |
| R14 | 03 |
| R15 | 03 |
| R16 | 03 |
| R17 | 03 |
| R18 | 03 |
| R19 | 03 |
| R20 | 03 |
| R21 | 03 |
| R22 | 03 |
| R23 | 03 |
| R24 | 03 |
| R25 | 03 |
| R26 | 03 |
| R27 | 03 |
| R28 | 03 |
| R29 | 03 |
| R30 | 03 |
| R31 | 03 |
| R32 | 02, 04, 05 |
| R40 | 03 |
| R41 | 03 |
| SC1 | 01, 06 |
| SC2 | 01 |

## Risks and gates

- Only R32 can be built now. Every other open row waits for Ryuzi's own server, web app and mobile app, and a simulated hosted service is an anti-goal of the spec, so 03 stays draft.
- 02 is cut in three, because one ticket held the export, its content and its way to the collector. 04 and 05 wait for 02, and each can be built without the other. R32 is delivered when all three are done.
- 04 decides what leaves the computer. Its review looks at the switches first: with every switch unset, no prompt, reply or tool input may go out beyond the recording.
- 02, 04 and 05 need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder to record what the reference exports, and a local OpenTelemetry collector that records what it receives. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan, because the family has no `delivered` requirement. 03 holds all 33 deferred requirements in one draft story, because the hosts spec of the server and web-app phase will restate and split them.

## Out of scope

- The design of Ryuzi's own server, web app, desktop app, editor extension and mobile app (product-parity, Out of scope).
- Handing a Session to an editor or desktop host: F13.
- The quota and usage of a Provider account: F04 (f04/R41, f04/R52).
- The not-available refusals of hosted commands and options: F03 and f01/R9.
- The withdrawn requirements R33 to R39, R42 and R43. 06 only reads what the variables of R42 switch.
