---
id: f04-provider-access-and-models/00
type: epic
title: "Cut the open work of F04 Provider access and models into tickets"
status: approved
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:187606ad5457da727f8cc1ecd6020490d25b6bd65b10b3fcb27f1dd47b88f5b6"
spec: docs/specs/2026-12-18-f04-provider-access-and-models/spec.md
spec_digest: "sha256:bc32a254a3e3beb7fec95a854e6af8ee10368f0cd15f249535b8dfecbc43695b"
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
- The routing, access and consent rules of the root spec (product-parity, "Routing, access and consent") bind R46 to R53, R58 to R68 and R70.
- Live Provider proof starts on OpenCode Free with a Model chosen at run time (ADR 0080). Only the live terminal scenarios can replay on Go under R63 (ADR 0084). Separate subscription sign-in checks stop after login and one reply (ADR 0014, ADR 0017).

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 A bearer token and an apiKeyHelper script authenticate requests | story | none | M | medium | review |
| 1 | 05 Subscription OAuth variables and workload identity federation sign a run in | story | none | M | medium | review |
| 1 | 06 The endpoint follows the base URL and a Unix socket, and account commands connect as recorded | story | none | M | low | review |
| 1 | 07 The shell without a credential matches its recordings | story | none | S | low | review |
| 1 | 08 The protected credential store refuses another Windows account | story | none | S | medium | apply |
| 1 | 13 --model with an unknown qualified alias matches its recording | story | none | S | low | review |
| 1 | 14 /model with an ID writes the recorded check and result rows | story | none | M | low | review |
| 1 | 15 The default-Model variables remap the aliases and the picker | story | none | M | low | review |
| 1 | 16 The helper Model that names the Session matches its recordings | story | none | S | low | review |
| 1 | 17 An unknown Model gets an assumed context window and the 1M window can be turned off | story | none | S | low | review |
| 1 | 18 Settings restrict and reorder the Models a user can select | story | none | M | low | review |
| 1 | 19 A Model family steps down to an older Model when the newest is refused | story | none | M | medium | review |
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
| 1 | 31 Hold the deferred rows: cloud platforms, host credentials, gateway sign-in and the signed Model catalog | story | none | M | low | review |
| 1 | 32 Connect and remove an OpenCode Go personal key | story | none | M | high | review |
| 1 | 46 Go on with another saved account at a limit, and pause when all are used up | story | none | M | high | review |
| 1 | 47 customHeadersHelper adds the headers a command prints to the model requests | story | none | M | medium | review |
| 1 | 48 A conversation of another account asks first, and a script can answer | story | none | M | high | review |
| 1 | 51 A Model near its end shows its retirement warning | story | none | S | low | review |
| 1 | 52 A sign-in survives a process that ends while it is renewed | story | none | M | high | review |
| 1 | 53 The requests of a Claude subscription name the version that Ryuzi follows | story | none | S | medium | review |
| 2 | 03 auth status names every key source as recorded | story | 02 | S | low | review |
| 2 | 04 auth login options and setup-token match the reference | story | 05 | M | medium | review |
| 2 | 12 --enable-auth-status reports the sign-in progress of a programmatic run | story | 02 | S | low | review |
| 2 | 26 modelPricing takes the reference's form from the user's settings | story | 25 | M | medium | review |
| 2 | 33 List Go Models and resolve their advertised APIs | story | 32 | M | medium | review |
| 2 | 45 Show three Go usage windows for a personal key | story | 32 | M | medium | review |
| 2 | 49 Managed settings block Models and lock the effort level | story | 18, 21 | M | medium | review |
| 2 | 50 The Stats tab shows the activity of past conversations | story | 25 | M | medium | review |
| 3 | 09 Settings and variables restrict sign-in | story | 04 | M | medium | review |
| 3 | 34 Sign in to OpenCode Go with a device code | story | 33 | M | high | review |
| 3 | 37 Stream Go Chat Completions, Responses and Messages with a personal key | story | 33 | M | high | review |
| 3 | 55 Managed settings price an organization's usage | story | 26 | S | low | review |
| 4 | 35 Renew the OpenCode Go account before expiry | story | 34 | M | high | review |
| 4 | 38 Stream Go GenerateContent for a Google Model | story | 37 | M | high | review |
| 4 | 40 Explain Go authentication, entitlement and limit refusals | story | 37 | S | medium | review |
| 4 | 54 Managed settings decide which Providers and organizations may be used | story | 09 | M | medium | review |
| 5 | 36 Sign out of the selected OpenCode Go account locally | story | 35 | S | high | review |
| 5 | 39 Stream Go Interactions and verify all five Model routes | story | 38 | M | high | review |
| 5 | 43 Replay a Free-limited terminal scenario once on Go | story | 38, 40 | M | high | review |
| 5 | 44 Stream Go requests with a signed-in OpenCode account | story | 35, 38, 40 | M | high | review |
| 6 | 41 Ask for a new OpenCode login after revocation | story | 36, 44 | S | high | review |
| 7 | 42 Show three Go usage windows for a signed-in account | story | 41, 45 | M | high | review |

7 waves; at most 31 tickets to build at the same time.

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
| R10 | 02, 03, 05 |
| R11 | 04, 05 |
| R12 | 05 |
| R13 | 06 |
| R14 | 07 |
| R15 | 08 |
| R16 | 09, 54 |
| R17 | 31 |
| R18 | 31 |
| R19 | 31 |
| R20 | 12 |
| R21 | 31 |
| R22 | 13 |
| R23 | 01 |
| R24 | 01 |
| R25 | 14 |
| R26 | 15 |
| R27 | 16 |
| R28 | 18, 49 |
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
| R41 | 25, 50 |
| R42 | 26, 55 |
| R46 | 01 |
| R47 | 27, 52, 53 |
| R48 | 01 |
| R49 | 01 |
| R50 | 01 |
| R51 | 01 |
| R52 | 28 |
| R53 | 01 |
| R54 | 29 |
| R55 | 30 |
| R57 | 06 |
| R58 | 32 |
| R59 | 33 |
| R60 | 37, 38, 39, 44 |
| R61 | 40, 44 |
| R62 | 42, 45 |
| R63 | 43 |
| R64 | 34 |
| R65 | 35 |
| R66 | 36 |
| R67 | 41 |
| R68 | 46 |
| R69 | 47 |
| R70 | 48 |
| R71 | 49 |
| R72 | 51 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The set has 38 tickets left to build, 6 of them drafts (30, 31, 39, 49, 54 and 55). The owner caps how many run at once by how many changes they can review. Agent's call: start with the fixture-comparison tickets (07, 13, 14, 20), which need no new measuring.
- 03 and 12 need 02's credential sources. 04 comes after 05, because Ryuzi reads the token that `setup-token` prints only from 05 on, and 09 after 04, whose Console line it uses. The cost lines in 25 come before the prices in 26 and the Stats tab with data in 50.
- Start the Go work with 32. Discovery (33) supplies the Model list checked at device login (34). Renewal (35) supplies the current account for logout races (36) and streaming (37). The Google routes (38, 39) extend the same dispatcher. Refusals (40) feed session recovery (41) and live reporting (43). Usage (42) needs the signed-out guard.
- Review the Go changes for credential isolation, billing and history consent. Prove them offline with synthetic data. Only the owner runs the separate live checks. Agent's call: split R60 across 37–39 and close it in 39. The terminal replay needs every route and has no dependency on the usage display.
- Unmeasured rows (04, 05, 09, 12, 18, 19, 22, 23, 24, 29, 30, 47, 48, 49, 51, 53, 54, 55) need a recording of the reference first. By the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder that happens in a worktree, because the reference lies outside the repository, and a live run that uses a sign-in needs the owner's go-ahead.
- 04 prints a credential on purpose, the one exception to the rule on credentials (ADR 0104). Its review looks at where else the token could go.
- 08, 27 and 28 have the gate `apply` and run in the main checkout: a person with a second Windows account (08), or with the owner's real sign-in (27, 28), carries them out. 28 spends a real reset credit.
- 02, 04 and 05 handle credentials: risk medium, and a reviewer checks that no credential reaches a screen, a log, a record or an export (spec, Behaviour).
- 10 and 11 are cancelled: the cloud platforms are deferred until after the first release (spec D29). 31 holds R17 and R18.
- 47, 48, 49 and 51 build what the reference added up to 2.1.358 (product-parity D50). 48 touches who may receive a conversation, so its review looks at ADR 0010, ADR 0075 and ADR 0101 first. 49, 54 and 55 wait for f09-settings-and-policy/26, and 30 for f05-turns-and-streaming/23: both are tickets of another spec.
- 53 moves the version that the requests of a Claude subscription name. It is merged only after one live reply with the owner's go-ahead. f10-extensions-and-hooks/27 compares a plugin's `engines` range with the same constant.
- 26 builds the form of `modelPricing` from the source, because the reference honours the setting from managed settings only. 55 records it and corrects 26 where the two differ.
- 52 closes a way to lose a sign-in. Agent's call: build it before the live proof of 27, which spends a real renewal.
- 31 is a draft that holds the deferred rows: R17 and R18 until after the first release, and R19, R21 and R31 until the hosts spec of the server and web-app phase exists.
- Withdrawn rows R43, R44, R45, R56 and R73 have no ticket.
- Agent's calls: 04 groups R3 and R5 (command-line sign-in), 05 groups R11 and R12 (environment sign-in), 20 groups R34 and R36 (effort fixtures), 21 groups R35 and R37 (effort option and cap). R16 and R42 are cut by their source (spec D33): 09 and 26 for what Ryuzi reads today, 54 and 55 for managed settings.

## Out of scope

- The stream-json record shapes (F01) and the control protocol subtypes (F11).
- General retry policy, rate limits, the overload fallback and budgets (F05). F04 owns Go's refusal messages and the live terminal test rule.
- The keybinding actions of the picker and the panels (F02).
- The vendor's hosted gateway, privacy settings and referral passes (F14).
