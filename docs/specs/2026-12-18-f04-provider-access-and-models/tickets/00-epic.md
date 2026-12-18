---
id: f04-provider-access-and-models/00
type: epic
title: "Cut the open work of F04 Provider access and models into tickets"
status: approved
<<<<<<< HEAD
approved: "2026-12-18 by alfin-efendy (delegated to Claude)"
approved_digest: "sha256:82a4750e9c93970970103fb01b87abb4f955b6ba2d6d03e713f8ff57c46c24b6"
=======
approved: "2026-12-18 by alfin-efendy (owner ruling 2026-12-18: live lane on OpenCode Free, ADR 0080)"
approved_digest: "sha256:e6a9683722de7b6555186ca6818eb8e7d1a79e5a599af7db756fbf1d6cb08fab"
>>>>>>> b86a3cfeab77c7e83aca23f6366c3d635b74d665
spec: docs/specs/2026-12-18-f04-provider-access-and-models/spec.md
spec_digest: "sha256:98c4c834784cfc67e1bb4c41d03e759eaa2ce75647ee1979b7418a2f8ed7b1b3"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F04 Provider access and models into tickets

## Outcome

A user who signs in, selects a Model and sets its effort finds, for each open requirement of F04, one ticket that builds it, and for each delivered requirement the record that it is done. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f04-provider-access-and-models Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` or `own` requirement its state, proof or gap, and ticket (ticket 01 for a delivered row, the ticket of the ledger's cell for an open one).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- The routing, access and consent rules of the root spec (product-parity, "Routing, access and consent") bind R46 to R53.
- Live Provider proof uses OpenCode Free with a Model chosen from the free catalog at run time (ADR 0080). A subscription Provider is checked only until login succeeds and one prompt gets a reply (ADR 0014, ADR 0017).

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 A bearer token and an apiKeyHelper script authenticate requests | story | none | M | medium | review |
| 1 | 04 auth login options and setup-token match the reference | story | none | M | low | review |
| 1 | 05 Subscription OAuth variables and workload identity federation sign a run in | story | none | M | medium | review |
| 1 | 06 The endpoint follows the base URL and a Unix socket, and account commands connect as recorded | story | none | S | low | review |
| 1 | 07 The shell without a credential matches its recordings | story | none | S | low | review |
| 1 | 08 The protected credential store refuses another Windows account | story | none | S | medium | apply |
| 1 | 09 Managed settings and variables restrict sign-in | story | none | M | low | review |
| 1 | 10 The cloud platforms are selected by their variables and authenticate | story | none | M | medium | review |
| 1 | 13 --model with an unknown qualified alias matches its recording | story | none | S | low | review |
| 1 | 14 /model with an ID writes the recorded check and result rows | story | none | S | low | review |
| 1 | 15 The default-Model variables remap the aliases and the picker | story | none | M | low | review |
| 1 | 17 An unknown Model gets an assumed context window and the 1M window can be turned off | story | none | S | low | review |
| 1 | 20 The Effort panel and the saved effort match their recordings | story | none | S | low | review |
| 1 | 21 --effort, its variable and maxEffortLevel apply in every mode | story | none | M | low | review |
| 1 | 22 Thinking is turned on, off or adaptive, with a token budget | story | none | M | low | review |
| 1 | 23 Fast mode is turned on or off per Session or saved | story | none | M | low | review |
| 1 | 24 The beta variables add headers to the Provider's requests | story | none | S | low | review |
| 1 | 25 /usage shows the recorded cost lines and the Stats tab | story | none | M | low | review |
| 1 | 27 A subscription account refreshes after expiry and reconnects, proven live | story | none | S | medium | apply |
| 1 | 28 A reset credit is redeemed after confirmation, proven live | story | none | S | medium | apply |
| 1 | 29 autoContinueAtUsageLimit waits for a usage limit and continues | story | none | M | low | review |
| 1 | 30 switchModelsOnFlag switches the Model when safeguards flag a message | story | none | M | low | review |
| 1 | 31 Host credentials, gateway sign-in and the signed Model catalog | story | none | M | low | review |
| 2 | 03 auth status names every key source as recorded | story | 02 | S | low | review |
| 2 | 11 /setup-bedrock and /setup-vertex change the platform's settings | story | 10 | M | low | review |
| 2 | 12 --enable-auth-status reports the sign-in progress of a programmatic run | story | 02, 10 | S | low | review |
| 2 | 16 The helper Model that names the Session matches its recordings | story | 15 | S | low | review |
| 2 | 18 Settings restrict and reorder the Models a user can select | story | 10 | M | low | review |
| 2 | 19 A Model the account cannot use falls back along the recorded ladder | story | 10 | M | low | review |
| 2 | 26 modelPricing prices the reported spend at contracted rates | story | 25 | S | low | review |

2 waves; at most 24 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 03 |
| R2 | 01 |
| R3 | 04 |
| R4 | 01 |
| R5 | 04 |
| R6 | 01 |
| R7 | 01 |
| R8 | 01 |
| R9 | 01 |
| R10 | 02 |
| R11 | 05 |
| R12 | 05 |
| R13 | 06 |
| R14 | 07 |
| R15 | 08 |
| R16 | 09 |
| R17 | 10 |
| R18 | 11 |
| R19 | 31 |
| R20 | 12 |
| R21 | 31 |
| R22 | 13 |
| R23 | 01 |
| R24 | 01 |
| R25 | 14 |
| R26 | 15 |
| R27 | 16 |
| R28 | 18 |
| R29 | 19 |
| R30 | 17 |
| R31 | 31 |
| R32 | 01 |
| R33 | 01 |
| R34 | 20 |
| R35 | 21 |
| R36 | 20 |
| R37 | 21 |
| R38 | 22 |
| R39 | 23 |
| R40 | 24 |
| R41 | 25 |
| R42 | 26 |
| R46 | 01 |
| R47 | 27 |
| R48 | 01 |
| R49 | 01 |
| R50 | 01 |
| R51 | 01 |
| R52 | 28 |
| R53 | 01 |
| R54 | 29 |
| R55 | 30 |
| R57 | 06 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The set has 30 tickets to build, one of them a draft, because the spec has 33 open rows and most of them need their own recording. The owner caps how many run at once by how many changes they can review. Agent's call: start with the fixture-comparison tickets (07, 13, 14, 20), which need no new measuring.
- Only four edges exist, each a real need. 03 waits for 02, because the fixture it compares holds the credentials that 02 reads. 11 waits for 10, because a platform must be selectable before its setup command is shown. 16 waits for 15 and 26 for 25, because each pair changes the same reading (the default-Model variables, the cost lines). Agent's call: the other tickets share test files and the settings reader and merge by added cases and key reads, so they have no edges.
- Unmeasured rows (04, 05, 09, 10, 11, 12, 18, 19, 22, 23, 24, 29, 30) need a recording of the reference first. By the measuring rules of `AGENTS.md` that happens in a worktree, because the reference lies outside the repository, and a live run that uses a sign-in needs the owner's go-ahead.
- 08, 27 and 28 have the gate `apply` and run in the main checkout: a person with a second Windows account (08), or with the owner's real sign-in (27, 28), carries them out. 28 spends a real reset credit.
- 02, 05 and 10 handle credentials: risk medium, and a reviewer checks that no credential reaches a screen, a log, a record or an export (spec, Behaviour).
- 10 and 11 keep R17 and R18 `in` under spec D3. A later ruling that withdraws the cloud platforms cancels both.
- 31 is a draft story that holds R19, R21 and R31 until the hosts spec of the server and web-app phase exists.
- Withdrawn rows R43, R44 and R45 have no ticket.
- Agent's calls: 04 groups R3 and R5 (command-line sign-in), 05 groups R11 and R12 (environment sign-in), 20 groups R34 and R36 (effort fixtures), 21 groups R35 and R37 (effort option and cap).

## Out of scope

- The stream-json record shapes (F01) and the control protocol subtypes (F11).
- Retries, rate limits, the overload fallback and budgets (F05).
- The keybinding actions of the picker and the panels (F02).
- The vendor's hosted gateway, privacy settings and referral passes (F14).
