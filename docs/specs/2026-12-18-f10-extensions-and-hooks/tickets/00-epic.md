---
id: f10-extensions-and-hooks/00
type: epic
title: "Cut the open work of F10 Extensions and hooks into tickets"
status: approved
approved: "2026-12-19 by alfin-efendy (delegated to the orchestrator: follow-ups from the old clones, owner 2026-12-19)"
approved_digest: "sha256:5657c95254987b089ab8f8150a047b3f2a2090848f7b1af4e48aeb68ea82b565"
spec: docs/specs/2026-12-18-f10-extensions-and-hooks/spec.md
spec_digest: "sha256:a6924a67840b037471370448ecdfdd1f9860a07ffd8099fa525c636b73097ca8"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F10 Extensions and hooks into tickets

## Outcome

An extension user finds, for each open requirement of F10, one ticket that builds it, and for each delivered requirement the record that it is done. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f10-extensions-and-hooks Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` requirement its state, proof or gap, and ticket (ticket 01 for a delivered row, the ticket of the ledger's cell for an open one).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- Ryuzi keeps the reference's hook, plugin and skill vocabulary under its own names (ADR 0046): `.ryuzi-plugin/` for the plugin folder, `RYUZI=1` and `RYUZI_ENTRYPOINT` for the hook environment, and the profile's own plugin cache.
- In print mode an untrusted workspace's hooks and the plugins its files enable run nothing (ADR 0052, owned by `f09/R38`).

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 Hooks declared in --settings and managed settings run | story | none | M | medium | review |
| 1 | 03 Command hooks send a heartbeat and read their other keys | story | none | M | medium | review |
| 1 | 04 Hook JSON output keys and the hook event reports are read | story | none | M | low | review |
| 1 | 05 PreToolUse updatedInput and ask match their fixtures | story | none | M | medium | review |
| 1 | 06 PostToolUse updated output and PostToolBatch run | story | none | M | low | review |
| 1 | 08 SessionStart sources and SessionEnd run | story | none | M | medium | review |
| 1 | 09 Stop failure and sub-agent hooks run | story | none | M | medium | review |
| 1 | 10 Compaction, notification and permission hooks run | story | none | M | medium | review |
| 1 | 11 Interrupt, model switch, setup and elicitation hooks run | story | none | M | low | review |
| 1 | 12 Configuration, instruction, directory and display hooks run | story | none | M | low | review |
| 1 | 13 Teammate, task and worktree hooks run | story | none | S | low | review |
| 1 | 14 Prompt, agent, http and tool server hooks run | story | none | M | medium | review |
| 1 | 15 Skill and agent front matter hooks apply while active | story | none | S | low | review |
| 1 | 16 The interactive shell runs hooks and disableAllHooks stops them | story | none | M | medium | review |
| 1 | 17 Skills and commands run their inline shell commands | story | none | M | medium | review |
| 1 | 19 The Skill tool keeps its listing within the budget | story | none | S | low | review |
| 1 | 20 Print runs a skill or a custom command from the prompt | story | none | M | low | review |
| 1 | 23 The skills panel and reload match their fixtures and skillOverrides | story | none | M | low | review |
| 1 | 25 Bundled skills and managed skills load or are turned off | story | none | M | low | review |
| 1 | 26 --plugin-dir reads zip files and folders and --plugin-url fetches one | story | none | M | medium | review |
| 1 | 27 Plugin manifest members are read and compared | story | none | M | low | review |
| 1 | 28 Plugins contribute agents, themes, monitors and other components | story | none | M | medium | review |
| 1 | 30 enabledPlugins and the install records match the reference | story | none | S | low | review |
| 1 | 31 plugin marketplace add accepts its options and matches its fixtures | story | none | M | low | review |
| 1 | 34 plugin uninstall, prune and restore-set-aside run | story | none | M | medium | review |
| 1 | 35 plugin enable and plugin disable switch an installed plugin | story | none | S | low | review |
| 1 | 36 plugin update updates an installed plugin | story | none | S | low | review |
| 1 | 37 plugin help, list and details print what the reference prints | story | none | S | low | review |
| 1 | 38 plugin validate checks a plugin or marketplace folder | story | none | S | low | review |
| 1 | 39 plugin init, tag and eval run | story | none | M | low | review |
| 1 | 40 The plugin panel flows and /reload-plugins match their recordings | story | none | M | medium | review |
| 1 | 42 /output-style switches output styles and changes the system prompt | story | none | M | low | review |
| 1 | 43 Agent files register agent types in the shell and from plugins | story | none | M | medium | review |
| 1 | 44 Hosted and editor plugin and skill capabilities | story | none | M | low | review |
| 1 | 48 code-review eval tests the code review on a repository | story | none | M | low | review |
| 2 | 07 UserPromptExpansion runs and prompt hook outputs match | story | 20 | S | low | review |
| 2 | 18 PreSkillShellCommand runs before an inline shell command | story | 17 | S | low | review |
| 2 | 21 Skill front matter keys match their fixtures | story | 17, 20 | M | low | review |
| 2 | 22 A skill with context fork runs in a sub-agent | story | 20 | M | medium | review |
| 2 | 24 /skill-doctor shows unused skills | story | 40 | M | low | review |
| 2 | 32 Marketplaces come from other sources and list, remove and update | story | 34 | M | medium | review |
| 2 | 41 Managed settings restrict plugins and marketplaces | story | 26 | M | medium | review |
| 2 | 45 SessionStart runs on shell --resume and --continue | story | 08 | S | medium | review |
| 2 | 46 Automatic compaction runs PreCompact, SessionStart and PostCompact | story | 08, 10 | M | medium | review |
| 2 | 47 A Stop hook's feedback is introduced in Ryuzi's own words | task | 09 | XS | low | review |
| 3 | 33 plugin install covers all scopes and options and its fixtures | story | 32 | M | medium | review |
| 4 | 29 A plugin's userConfig options are set and kept | story | 33 | M | high | review |

4 waves; at most 36 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 02 |
| R2 | 03 |
| R3 | 04 |
| R4 | 01 |
| R5 | 05 |
| R6 | 06 |
| R7 | 06 |
| R8 | 07 |
| R9 | 08, 45, 46 |
| R10 | 08 |
| R11 | 09, 47 |
| R12 | 09 |
| R13 | 10, 46 |
| R14 | 10 |
| R15 | 11 |
| R16 | 11 |
| R17 | 11 |
| R18 | 11 |
| R19 | 12 |
| R20 | 12 |
| R21 | 18 |
| R22 | 13 |
| R23 | 13 |
| R24 | 14 |
| R25 | 03 |
| R26 | 16 |
| R27 | 16 |
| R28 | 16 |
| R29 | 04 |
| R30 | 15 |
| R31 | 44 |
| R32 | 01 |
| R33 | 19 |
| R34 | 20 |
| R35 | 21 |
| R36 | 21 |
| R37 | 22 |
| R38 | 17 |
| R39 | 23 |
| R40 | 23 |
| R41 | 24 |
| R42 | 25 |
| R43 | 25 |
| R44 | 44 |
| R45 | 20 |
| R46 | 26 |
| R47 | 26 |
| R48 | 27 |
| R49 | 28 |
| R50 | 28 |
| R51 | 29 |
| R52 | 27 |
| R54 | 30 |
| R55 | 31 |
| R56 | 32 |
| R57 | 32 |
| R58 | 33 |
| R59 | 29, 34 |
| R60 | 35 |
| R61 | 36 |
| R62 | 37 |
| R63 | 38 |
| R64 | 39 |
| R65 | 39 |
| R66 | 40 |
| R67 | 40 |
| R68 | 41 |
| R70 | 44 |
| R71 | 44 |
| R72 | 42 |
| R73 | 43 |
| R75 | 16 |
| R76 | 48 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The hook tickets (02 to 16) all change the one hook runner and its event table. Each owns its own events and has no edge to the others, because a merge conflict is a few lines. Agent's call: the owner may chain them in number order instead.
- 18 waits for 17, because the PreSkillShellCommand hook fires before the inline shell step that 17 builds.
- The tickets whose first criterion records the reference ("is recorded as a fixture") need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead. Recordings that need a network address use loopback addresses only (14, 26, 29, 32).
- 02, 03, 05, 08, 09, 10, 14, 16, 17, 22, 26, 28, 29, 32, 33, 34, 40, 41 and 43 are risk medium: each changes a runner, an install path or a record that other tickets of the family also touch.
- Most tickets have no edge, so wave 1 is wide. The owner caps how many run at once by how many changes they can review. Agent's call: start with the tickets that need no recording of the reference (02, 16, 19, 20, 23, 30, 31, 33, 43), then the hook events in number order.
- 44 stays draft: R31, R44, R70 and R71 are deferred to the server and web-app phase, and the hosts spec does not exist yet.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan. The hook events are grouped by the feature that fires them, as the spec's D9 does. 20 groups R34 and R45, because both are about running a command from the prompt. 23 groups R39 and R40, because both are about the skills a Session lists. 43 owns a plugin's agent types, and 28 owns the rest of R49.

## Out of scope

- The trust gate for a workspace's hooks and plugins: `f09/R38`.
- The records that report hook events and the plugin install record: `f01/R26` and F01's records.
- The tool servers a plugin declares and their connection: F11.
- What an agent type does once the Agent tool runs it: F12.
- The vendor's skill and plugin catalog tools and its web account: F14.
