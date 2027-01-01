---
id: f13-host-handoff/00
type: epic
title: "Cut the open work of F13 host handoff into tickets"
status: approved
approved: "2027-01-01 by alfin-efendy"
approved_digest: "sha256:f80d54215c560270b1f1bcfd8de81048711e82e2df2f3ebf9fbb86bd77a71974"
spec: docs/specs/2026-12-18-f13-host-handoff/spec.md
spec_digest: "sha256:39c097131f848d644e025824f82c497f9d4fb203a683e5dc2770269071120d83"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F13 host handoff into tickets

## Outcome

An agent finds, for each open requirement of F13, one ticket that builds it, and for each deferred requirement the draft story that holds it. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f13-host-handoff Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` requirement its state, proof or gap, and ticket (the ticket of the ledger's cell).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is all 15 requirement rows and surface rows up to at least 20 rows in all (product-parity Constraints; the orchestrator's ruling for ticket 19).
- The first release is the terminal program on Windows (product-parity/D7). Local terminal and clipboard integration is in it, whole (product-parity/D9). Handing a Session to an editor or desktop host is deferred to Ryuzi's own hosts (product-parity/D17), and its measurements stay open for them (product-parity/D18).
- Identity: Ryuzi never registers the reference's protocol scheme, installs the reference's editor extension or opens the vendor's desktop app (product-parity/D1, ADR 0001).

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 A copy takes the reference's paths and names them in its notice | story | none | M | medium | review |
| 1 | 06 The handle-uri option opens a terminal in the link's folder | story | none | M | low | review |
| 1 | 08 Hand a Session to an editor or desktop host, and the Linux and macOS terminals | story | none | M | low | review |
| 1 | 10 A Session remembers where the clone of its GitHub repository is | story | none | S | low | review |
| 2 | 03 The copy command copies the Nth latest reply | story | 02 | S | low | review |
| 2 | 05 Start registers the deep link handler with the operating system | story | 06 | M | medium | review |
| 2 | 07 A Session launched from a deep link takes the four launch options | story | 06 | S | low | review |
| 2 | 09 An install link opens a Session with /plugin install filled in | story | 06 | S | medium | review |
| 3 | 04 The copy command offers a picker of code blocks and quotes | story | 03 | M | low | review |

3 waves; at most 5 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 03 |
| R2 | 04 |
| R3 | 02 |
| R4 | 08 |
| R5 | 05 |
| R6 | 06 |
| R7 | 07 |
| R8 | 08 |
| R9 | 08 |
| R10 | 08 |
| R11 | 08 |
| R12 | 08 |
| R13 | 08 |
| R14 | 08 |
| R15 | 08 |
| R16 | 08 |
| R17 | 08 |
| R18 | 09 |
| R19 | 10 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- 02, 03 and 04 all change the `/copy` command and the copy path, so they are chained: 03 waits for 02, and 04 waits for 03.
- 06 and 07 both change the deep link launch, so 07 waits for 06. 09 adds one action to the link parser of 06 and waits for it too. 10 writes the key that 06 reads, and either may be built first. 05 stands apart: it registers the handler, it does not launch.
- Every ticket except 01 and 08 records the reference first, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. They need the pinned reference build, run in a worktree, and need the owner's go-ahead for any live run that uses a sign-in. The clipboard tickets (02 to 04) read the clipboard back through a synthetic clipboard and restore it. The deep link tickets (05 to 07, 09 and 10) run with an isolated profile. 05 writes a real registry only on a hosted Windows runner (AS6), and every other run uses a stand-in for `reg`.
- 05 is risk medium: it writes to the operating system's registry of protocol handlers.
- 08 stays draft: R4 and R8 to R17 are deferred, to the further platforms phase (R4, R15) and to the server and web-app phase (R8 to R14, R16, R17), and the specs of those phases do not exist yet.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan, and records that no requirement of this family is delivered. 02 takes R3 first because R1 and R2 write through its copy path. 08 groups all eleven deferred rows, because none can be built before its phase.

## Out of scope

- The design of Ryuzi's editor extension and desktop app: the server and web-app phase.
- Browser, mobile and voice capabilities, and remotely owned Sessions: F14.
- The tool server protocol the editor extension speaks: F11.
- `/terminal-setup` and the terminal's key bindings: F02.
