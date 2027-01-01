---
id: f15-distribution-and-support/00
type: epic
title: "Cut the open work of F15 Distribution and support into tickets"
status: approved
approved: "2027-01-01 by alfin-efendy"
approved_digest: "sha256:3de36b288f9e7d1c0c7888185f54d2a49452333bf1a40f78087ba4bf14531be5"
spec_digest: "sha256:de311d1cbc1eaec02704375695417663fa64a6a71a2a60120b816010a3537d69"
spec: docs/specs/2026-12-18-f15-distribution-and-support/spec.md
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F15 Distribution and support into tickets

## Outcome

A maintainer finds, for each open `in` requirement of F15 (the diagnosis report, the version limits, the release notes, the clean install and the Windows Terminal certification), one ticket that builds it, for every deferred requirement a draft story that holds it until its phase, and for the family's success criteria the record that they hold. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f15-distribution-and-support Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` requirement its state, proof or gap, and ticket (the ledger's cell). Held before the plan (ticket 01).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family covers every requirement row (research/verification.md).

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 The doctor report follows the reference in its header, settings errors and redaction | story | none | M | medium | review |
| 1 | 04 Managed version limits stop the start of a version outside the range | story | none | M | medium | review |
| 1 | 05 /changelog shows what is new in Ryuzi and can be searched | story | none | M | low | review |
| 1 | 09 Install, update, import, purge and the rest of the report wait for their phases | story | none | M | low | review |
| 1 | 10 conpty-capture runs on Windows Terminal's console host | task | none | S | medium | review |
| 1 | 12 The executable needs no DLL that Windows does not bring | task | none | S | medium | review |
| 1 | 15 A person checks a release in Windows Terminal with a short list | story | none | S | low | review |
| 2 | 03 The doctor report lists permission rule warnings, invalid variables and the version lines | story | 02 | M | low | review |
| 2 | 06 The hand-fetched executable runs on a clean Windows | story | 12 | M | medium | review |
| 2 | 11 doctor warns when the shell is slow to start | story | 02 | S | low | review |
| 2 | 13 Keys, pastes and the mouse are the reference's on both console hosts | story | 10 | M | medium | review |
| 2 | 14 What the reference draws is compared on both console hosts | story | 10 | M | medium | review |
| 3 | 08 Ryuzi's terminal tests pass on Windows Terminal's console host | story | 10, 13, 14 | M | medium | review |

3 waves; at most 8 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 02 |
| R2 | 02 |
| R3 | 03 |
| R4 | 03 |
| R5 | 02 |
| R6 | 03 |
| R7 | 09 |
| R8 | 09 |
| R10 | 09 |
| R11 | 09 |
| R12 | 09 |
| R13 | 06, 12 |
| R14 | 09 |
| R15 | 09 |
| R16 | 09 |
| R17 | 04 |
| R19 | 05 |
| R20 | 09 |
| R21 | 09 |
| R23 | 08, 10, 13, 14, 15 |
| R24 | 09 |
| R27 | 11 |
| R28 | 09 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- Tickets 02 and 03 both change `doctor.rs`, so 03 waits for 02. Both need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, and run in a worktree because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- Build 12, 02, 05 and 10 first. 12 repairs a fault: today's release executable does not start on a Windows without the Visual C++ runtime. 11 adds the report's first warning after 02. 05 builds `/changelog`, the name of 2.1.358 for `/release-notes`.
- 06 runs on a GitHub Windows runner, which costs Windows minutes of the private repository. A person starts it. The runner has the Visual C++ runtime, so 06 cannot see that it is missing. 12 does.
- The Windows Terminal certification is 10, then 13 and 14, then 08, and 15 beside them (product-parity/D51). 10 gives the capture tool the console host of Windows Terminal. 13 and 14 record the reference on both hosts, and 08 runs Ryuzi's whole terminal lane there. 08 can find faults in every family. 15 needs the owner for a quarter of an hour. 07, a program that drives the window, is cancelled.
- 04 stays a draft: it waits for f09-settings-and-policy/26. 09 stays a draft for the deferred rows.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan, because the family had no `delivered` requirement. 09 holds all twelve deferred requirements in one draft story, because each phase's spec will restate and split them.

## Out of scope

- Building the installer, the updater, import and purge (R14, R15, R16, R20, R21).
- Providers, sign-in and quota: F04. Settings files, errors and managed policy as sources: F09.
- The withdrawn requirements R9, R18, R25 and R26.
