---
id: f09-settings-and-policy/00
type: epic
title: "Cut the open work of F09 Settings and policy into tickets"
status: approved
approved: "2026-12-18 by alfin-efendy (delegated to Claude)"
approved_digest: "sha256:cd19d9b42345755d132d494df5627dd108eaa7f7dc8126509381f915ad2cea38"
spec: docs/specs/2026-12-18-f09-settings-and-policy/spec.md
spec_digest: "sha256:112a630483f6eb1544243007ddec1a28f9b445720055a6c943d8a28b1076aee0"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F09 Settings and policy into tickets

## Outcome

A returning user finds, for each open requirement of F09, one ticket that builds it, and for each delivered requirement the record that it is done. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f09-settings-and-policy Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` requirement its state, proof or gap, and ticket (ticket 01 for a delivered row, the ticket of the ledger's cell for an open one).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- Ryuzi's profile is `~/.ryuzi/` with `~/.ryuzi.json` (ADR 0004), and its project settings are `.ryuzi/settings.json` and `.ryuzi/settings.local.json` (ADR 0005); its git excludes rule is `**/.ryuzi/settings.local.json`.
- Ryuzi never requests remote managed settings or policy limits (ADR 0016). File-based managed settings stay in this family at Ryuzi's own locations. They are measured now in a disposable Docker container that runs the reference's Linux build of version 2.1.358, with `/etc/claude-code` written inside the container (product-parity/D35). Nothing is written to a folder or a registry key of the development machine. The Windows folder path and the HKLM and HKCU policy keys stay on static reading until a disposable Windows machine exists.

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 The profile folder variable takes an empty value and a tilde as recorded | story | none | S | low | review |
| 1 | 03 The --settings source wins over the three files | story | none | M | medium | review |
| 1 | 05 --safe-mode turns every customization source off | story | none | M | medium | review |
| 1 | 07 A skipped settings file writes the recorded notice in print mode | story | none | M | low | review |
| 1 | 08 The Settings Error dialog matches its recordings | story | none | M | low | review |
| 1 | 10 The first submission lists the local settings file in the git excludes file | story | none | S | low | review |
| 1 | 11 A settings deny and an ask rule decide a call as recorded | story | none | S | low | review |
| 1 | 12 Bash rule forms match compound commands, pipes, $( ) and wildcards as recorded | story | none | M | medium | review |
| 1 | 13 File-tool rule forms match Write, Glob and Grep as recorded | story | none | M | medium | review |
| 1 | 14 A rule that never matches or allows too much is named | story | none | M | low | review |
| 1 | 15 A permission message names the allow rule and honours the hide variable | story | none | S | low | review |
| 1 | 16 A lasting choice at a prompt saves its rule as recorded | story | none | M | medium | review |
| 1 | 17 The /permissions panel navigates and exits as recorded | story | none | S | low | review |
| 1 | 18 Adding and deleting rules in the panel follow the recordings | story | none | M | medium | review |
| 1 | 19 A tracked local settings file is recorded in the profile | story | none | S | low | review |
| 1 | 20 The start-up question for --add-dir wraps as recorded | story | none | S | low | review |
| 1 | 21 /add-dir matches its lifecycle and digit recordings | story | none | M | medium | review |
| 1 | 22 The Workspace tab of /permissions adds and removes folders as recorded | story | none | S | low | review |
| 1 | 23 The block-outside-directories keys refuse reads and writes in every mode | story | none | M | medium | review |
| 1 | 24 /config opens the settings list and sets a setting by key | story | none | M | medium | review |
| 1 | 25 The trust state lock waits as the lock-wait variable allows | story | none | S | low | review |
| 1 | 30 Hold the deferred rows of settings and policy | story | none | M | low | review |
| 1 | 31 A deny or ask rule can name one parameter of a tool server's tool | story | none | M | medium | review |
| 1 | 32 A damaged state file ends a print run, or is restored from its backup | story | none | M | medium | review |
| 1 | 33 A worktree of another repository asks before it is used | story | none | S | medium | review |
| 1 | 34 The trust dialog names the folder or repository and gives one warning | story | none | S | medium | review |
| 1 | 35 Three switches of the user's settings win over the project's | story | none | S | medium | review |
| 1 | 36 A numeric variable reads its unit as the reference does | story | none | S | low | review |
| 2 | 04 --setting-sources loads only the listed sources | story | 03 | S | low | review |
| 2 | 06 --restricted removes the code-running tools and the file sources | story | 03 | M | medium | review |
| 2 | 09 A settings writer orders every nested object and warns about each unloaded member | story | 07 | M | medium | review |
| 2 | 37 The block keys also hold for shell commands, settings files and worktrees | story | 23 | M | high | review |
| 3 | 26 File-based managed settings form the highest-priority source | story | 03, 05, 06 | M | medium | review |
| 3 | 38 Restricted mode confines the file tools and leaves no approval to a rule | story | 06 | M | medium | review |
| 4 | 27 Managed sources and the parent tier compose as recorded | story | 26 | M | medium | review |
| 4 | 28 Policy helpers compute managed settings at start-up | story | 26 | M | medium | review |
| 4 | 29 The source locks and the managed WebFetch switch act as recorded | story | 26 | M | medium | review |

4 waves; at most 29 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 01 |
| R2 | 02 |
| R3 | 03, 26, 35 |
| R4 | 01, 36 |
| R5 | 03 |
| R6 | 04 |
| R7 | 05 |
| R8 | 06, 38 |
| R9 | 07 |
| R10 | 07 |
| R11 | 07 |
| R12 | 08 |
| R13 | 09 |
| R14 | 10 |
| R15 | 11 |
| R16 | 12 |
| R17 | 13 |
| R18 | 01 |
| R19 | 11 |
| R20 | 14 |
| R21 | 15 |
| R22 | 16 |
| R23 | 17 |
| R24 | 18 |
| R25 | 18 |
| R26 | 30 |
| R27 | 26 |
| R28 | 27 |
| R29 | 28 |
| R30 | 29 |
| R32 | 30 |
| R33 | 01, 34 |
| R34 | 01, 34 |
| R35 | 25 |
| R36 | 01 |
| R37 | 01 |
| R38 | 01 |
| R39 | 19 |
| R40 | 30 |
| R41 | 30 |
| R42 | 20 |
| R43 | 21 |
| R44 | 22 |
| R45 | 23, 37 |
| R46 | 30 |
| R47 | 24 |
| R49 | 31 |
| R50 | 32 |
| R51 | 33 |
| R52 | 29 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- Most tickets share the settings reader and the permission layer, so they have few edges: each changes its own rows and a merge conflict is a few lines. Agent's call: the owner may chain them in number order instead.
- 37 waits for 23 and 38 for 06, because each goes on with the keys and the mode that the other reads. 37 is risk high: it changes what bypassPermissions may run. 14 and 31 change the same check of a rule, so the one that lands second adds its cases to the other's table. 35 settles the last part of R3 with 26, so the ledger names 26 for R3 and its gap names 35.
- 04 and 06 wait for 03, because both act on the sources that `--settings` joins. 26 waits for 03 for the same reason, and 27, 28 and 29 wait for 26, because each builds on the managed source.
- 03, 06 and 26 are worth building first. Tickets of F04, F07, F08, F10, F11 and F15 wait for the managed source of 26 and stay draft until it is there, and f08-actions-and-tools/23 waits for the `--settings` source of 03.
- The tickets whose first criterion records the reference need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- 26 to 29 record the reference in a disposable Docker container, and write no folder or registry key of the development machine (product-parity/D35). The container runs the reference's Linux build of version 2.1.358 with `/etc/claude-code` written inside it, against the mock Provider with a dummy key and no account. 26 creates the Dockerfile and the image, because 27, 28 and 29 wait for it. F10's ticket 41 reuses the image and stays draft until 26 is done. Ryuzi's comparison tests run in the same container, where Ryuzi reads its own system folder. The Windows folder path and the HKLM and HKCU policy keys stay on static reading until a disposable Windows machine exists. 30 stays draft: R26 is deferred to the server and web-app phase, whose first item is auto mode (product-parity/D21), and is built with auto mode, not as a separate item; R32 to the further platforms phase, and R40, R41 and R46 to the server and web-app phase.
- 01 recorded R4, R33 and R34 as delivered before the plan. 2.1.358 opened them again, and the ledger names the ticket of each.
- 03, 05, 06, 09, 16, 18, 21, 23, 24, 26 to 29, 31 to 35 and 38 are risk medium: each changes a decision, a launch path or a file that other tickets also touch.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan. R31 is withdrawn and covered by no ticket. 26 completes R3, whose first three tiers 03 delivers, so the ledger names 26 for R3. The Dockerfile goes in a new folder under `tools/`, which 26 names. Ryuzi's system folder on Linux is `/etc/ryuzi`, the identity substitution of `/etc/claude-code` under ADR 0004. Ryuzi's Windows system folder and policy keys are decided by an ADR with the Windows measurement, outside 26 to 29. `RYUZI_MANAGED_SETTINGS_PATH` and `RYUZI_DISABLE_ADMIN_ENV_UNION` are the names that ADR 0004's rule gives `CLAUDE_CODE_MANAGED_SETTINGS_PATH` and `CLAUDE_CODE_DISABLE_ADMIN_ENV_UNION`. The mock Provider runs inside the container, because it refuses a non-loopback address. Ryuzi's Linux build is only the harness of the managed-settings comparisons, not a Linux parity result (product-parity/D16).

## Out of scope

- The permission modes, the permission prompts and the keys that set a permission mode: F08.
- The hooks themselves and the project server question: F10 and F11.
- `/status` and `/cost`: F04. The environment update that announces an added folder: F07.
- Organizational policy from the vendor's account services: F14.
