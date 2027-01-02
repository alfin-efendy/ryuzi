---
id: f10-extensions-and-hooks/00
type: epic
title: "Cut the open work of F10 Extensions and hooks into tickets"
status: approved
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:c0c1fd0249277f91c5b1eb10b93b6d030f759e46a7e7b5cee33d718f416db426"
spec: docs/specs/2026-12-18-f10-extensions-and-hooks/spec.md
spec_digest: "sha256:102181e8eb74a152d83860f17643fb321a4cd0c33c2e4609d5ee65c7ae34ef39"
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
| 1 | 14 Prompt and agent hooks run | story | none | M | medium | review |
| 1 | 15 Skill and agent front matter hooks apply while active | story | none | S | low | review |
| 1 | 16 The interactive shell runs hooks and disableAllHooks stops them | story | none | M | medium | review |
| 1 | 19 The Skill tool keeps its listing within the budget | story | none | S | low | review |
| 1 | 20 Print runs a skill or a custom command from the prompt | story | none | M | medium | review |
| 1 | 23 The skills panel and reload match their fixtures and skillOverrides | story | none | M | low | review |
| 1 | 25 Bundled skills are listed, loaded and turned off, with /simplify as the first | story | none | M | medium | review |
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
| 1 | 40 Plugin changes reach the running session | story | none | M | medium | review |
| 1 | 42 /output-style switches output styles and changes the system prompt | story | none | M | low | review |
| 1 | 43 Agent files register agent types in the shell and from plugins | story | none | M | medium | review |
| 1 | 44 Hosted and editor plugin and skill capabilities | story | none | M | low | review |
| 1 | 49 A hook's message, stop answer and terminal sequence act on every event | story | none | M | medium | review |
| 1 | 50 Hooks run in the background and say how they ended | story | none | M | medium | review |
| 1 | 51 PostToolUse and PostToolUseFailure run after every tool | story | none | M | medium | review |
| 1 | 52 A hook's input names the Model, a prompt's images and the work still running | story | none | M | low | review |
| 1 | 53 A PreToolUse hook defers a call and a resume finishes it | story | none | M | medium | review |
| 1 | 55 CwdChanged and FileChanged run, and hooks choose the files to watch | story | none | M | medium | review |
| 1 | 56 HTTP hooks run within the addresses and variables that settings allow | story | none | S | medium | review |
| 1 | 57 Tool server hooks run, try again and say when they got no answer | story | none | S | medium | review |
| 1 | 58 A skill's body replaces its placeholders, names and variables | story | none | M | low | review |
| 1 | 59 Added folders contribute skills, commands and agents, and an oversized front matter does not load | story | none | M | medium | review |
| 1 | 60 A plugin's manifest names its own commands, agents, skills and hooks | story | none | M | medium | review |
| 1 | 61 Start-up sets up declared marketplaces and fetches the user's enabled plugins | story | none | M | medium | review |
| 1 | 62 Settings declare marketplaces by both names, and the shell updates their plugins | story | none | S | low | review |
| 1 | 63 A marketplace renames, removes and shares its plugins | story | none | M | medium | review |
| 1 | 65 A plugin is installed from a git repository of its own | story | none | M | medium | review |
| 1 | 66 A plugin is installed from npm or from an archive | story | none | M | medium | review |
| 1 | 67 A plugin's own npm packages are installed with it | story | none | M | medium | review |
| 1 | 69 Marketplaces survive missing Git LFS, moved hosts and unpushed changes | story | none | M | medium | review |
| 1 | 73 A plugin with a hooks module loads without it and says so | story | none | S | low | review |
| 1 | 74 Skills of the managed folder load | story | none | S | low | review |
| 2 | 07 UserPromptExpansion runs and prompt hook outputs match | story | 20 | S | low | review |
| 2 | 17 Skills and commands run their inline shell commands | story | 20 | M | medium | review |
| 2 | 22 A skill with context fork runs in a sub-agent | story | 20 | M | medium | review |
| 2 | 32 Marketplaces come from other sources and list, remove and update | story | 34 | M | medium | review |
| 2 | 41 Managed settings restrict plugins and marketplaces | story | 26 | M | medium | review |
| 2 | 45 SessionStart runs on shell --resume and --continue | story | 08 | S | medium | review |
| 2 | 46 Automatic compaction runs PreCompact, SessionStart and PostCompact | story | 08, 10 | M | medium | review |
| 2 | 47 A Stop hook's feedback is introduced in Ryuzi's own words | task | 09 | XS | low | review |
| 2 | 54 SessionStart hooks hold across resume, clear and compaction | story | 08 | M | medium | review |
| 2 | 70 The Discover view of the plugin panel installs a plugin | story | 40 | M | medium | review |
| 2 | 79 /run and /run-skill-generator start the project's app | story | 25 | M | low | review |
| 2 | 81 Skills change settings, permission rules and keys | story | 25 | M | medium | review |
| 2 | 82 workflow-authoring teaches the Model to write a workflow | story | 25 | M | low | review |
| 2 | 84 plugin-authoring teaches the Model to write a mod | story | 25 | S | low | review |
| 3 | 18 PreSkillShellCommand runs before an inline shell command | story | 17 | S | low | review |
| 3 | 21 Skill front matter keys match their fixtures | story | 17, 20 | M | low | review |
| 3 | 24 /skill-doctor shows unused skills | story | 70 | M | low | review |
| 3 | 33 plugin install covers all scopes and options and its fixtures | story | 32 | M | medium | review |
| 3 | 64 Managed pluginRedirects moves a plugin to its vetted copy | story | 41, 63 | S | medium | review |
| 3 | 72 The Marketplaces view of the plugin panel adds, updates and removes a marketplace | story | 70 | S | medium | review |
| 3 | 75 /code-review finds the bugs of a change | story | 22, 25 | M | medium | review |
| 3 | 77 /security-review reports the vulnerabilities of a branch | story | 17, 25 | S | low | review |
| 3 | 80 /verify shows that a change works in the running app | story | 79 | S | low | review |
| 3 | 83 dataviz guides a chart and checks its colours | story | 79 | M | low | review |
| 4 | 29 A plugin's userConfig options are set and kept | story | 33 | M | high | review |
| 4 | 48 code-review eval tests the code review on a repository | story | 75 | M | low | review |
| 4 | 76 /code-review fixes its findings, posts them and reviews a stack | story | 75 | M | medium | review |
| 4 | 78 /commit and /pr make a commit and a pull request | story | 17, 21, 25 | M | medium | review |
| 5 | 68 A plugin's options reach its servers, hooks and skills, and its bundled server starts | story | 29 | M | medium | review |
| 5 | 71 The Installed view of the plugin panel switches, configures and removes a plugin | story | 29, 35, 36, 70 | M | medium | review |
| 5 | 85 /eval-builder builds the cases that test /code-review | story | 25, 48 | M | low | review |

5 waves; at most 54 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 02 |
| R2 | 03 |
| R3 | 04, 49 |
| R4 | 01 |
| R5 | 05, 53 |
| R6 | 06, 51 |
| R7 | 06 |
| R8 | 07, 52 |
| R9 | 08, 45, 46, 54 |
| R10 | 08 |
| R11 | 09, 47, 52 |
| R12 | 09 |
| R13 | 10, 46 |
| R14 | 10 |
| R15 | 11 |
| R16 | 11 |
| R17 | 11 |
| R18 | 11 |
| R19 | 12, 55 |
| R20 | 12 |
| R21 | 18 |
| R22 | 13 |
| R23 | 13 |
| R24 | 14, 56, 57 |
| R25 | 03, 50 |
| R26 | 16 |
| R27 | 16 |
| R28 | 16 |
| R29 | 04 |
| R30 | 15 |
| R31 | 44 |
| R32 | 01, 59 |
| R33 | 19 |
| R34 | 20, 58 |
| R35 | 21, 58 |
| R36 | 21 |
| R37 | 22 |
| R38 | 17 |
| R39 | 23 |
| R40 | 23 |
| R41 | 24 |
| R42 | 25, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85 |
| R43 | 74 |
| R44 | 44 |
| R45 | 20, 59 |
| R46 | 26 |
| R47 | 26 |
| R48 | 27 |
| R49 | 28, 60, 68 |
| R50 | 28 |
| R51 | 29, 68 |
| R52 | 27 |
| R54 | 30, 61 |
| R55 | 31, 61, 62 |
| R56 | 32, 69 |
| R57 | 32, 62, 69 |
| R58 | 33, 65, 66, 67 |
| R59 | 29, 34, 69 |
| R60 | 35 |
| R61 | 36 |
| R62 | 37 |
| R63 | 38 |
| R64 | 39 |
| R65 | 39 |
| R66 | 70, 71, 72 |
| R67 | 40 |
| R68 | 41 |
| R70 | 44 |
| R71 | 44 |
| R72 | 42 |
| R73 | 43, 59 |
| R75 | 16 |
| R76 | 48 |
| R77 | 09, 52 |
| R78 | 63 |
| R79 | 64 |
| R80 | 73 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The hook tickets (02 to 16 and 49 to 57) all change the one hook runner and its event table. Each owns its own events and has no edge to the others, because a merge conflict is a few lines. Agent's call: the owner may chain them in number order instead.
- 18 waits for 17, because the PreSkillShellCommand hook fires before the inline shell step that 17 builds. 17 waits for 20, because a command that fails in `-p "/<name>"` decides the exit status of that run.
- The `/plugin` panel is built in one line: 40 reloads the plugins of a running session, 70 makes the panel more than a read-only list, and then 71, 72 and the Stats view of 24 use its screens. 71 also waits for 29, 35 and 36, whose commands it offers.
- The faults that the reference fixed after 2.1.337 and that Ryuzi has today are collected by area: 54 (SessionStart), 58 (placeholders) and 69 (marketplaces). The others are criteria of the ticket that builds the part.
- 51 and 52 end with an amendment of ADR 0046 and ADR 0068, whose texts they make true.
- 66 cannot record a download over https, because the harness reaches no other host. Its archive part is tested against the code that was read.
- 02, 41, 64 and 74 stay draft until f09-settings-and-policy/26 is done, which builds the container for managed settings. 84 stays draft until the spec of mods exists, because its skill teaches how to write one.
- The bundled skills of ADR 0109 are 25 and 75 to 85. 25 builds the table that all of them use, the switches and `/simplify`, so the others wait for it. 79 adds files to a bundled skill, and 80 and 83 need them. 75 waits for 22, because a review runs as a forked skill, and 48 waits for 75, because it runs the review for each case. 77 and 78 wait for 17, whose inline shell step fills in the output of git, and 78 for 21, whose tool rules keep a commit inside its bounds. Each of these tickets tries its skill once on a real Model, which needs the owner's yes.
- 73 holds what is true until Ryuzi runs mods: a plugin loads without its module and says so. The mods themselves get a spec of their own, which follows (owner, 2027-01-01). Nothing in this set waits for it but 84.
- The tickets whose first criterion records the reference ("is recorded as a fixture") need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead. Recordings that need a network address use loopback addresses only (14, 26, 29, 56, 57, 61, 65, 66, 67, 69).
- 02, 03, 05, 08, 09, 10, 14, 16, 17, 22, 25, 26, 28, 40, 41, 43, 45, 46, 49, 50, 51, 53 to 57, 59 to 61, 63 to 72, 75, 76, 78 and 81 are risk medium: each changes a runner, an install path or a record that other tickets of the family also touch. 29 is risk high, because it stores secrets.
- Most tickets have no edge, so wave 1 is wide. The owner caps how many run at once by how many changes they can review. Agent's call: start with 16 and 30, whose first criteria need no new recording, then 54, 58 and 69, whose faults Ryuzi has today, then 20, 25 and 40, which others wait for, then the hook events in number order. Of the bundled skills, 75 comes first after 25.
- 44 stays draft: R31, R44, R70 and R71 are deferred to the server and web-app phase, and the hosts spec does not exist yet.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan. The hook events are grouped by the feature that fires them, as the spec's D9 does. 20 groups R34 and R45, because both are about running a command from the prompt. 23 groups R39 and R40, because both are about the skills a Session lists. 43 owns a plugin's agent types, 60 the manifest's own paths, 68 the use of a plugin's options and its bundled server, and 28 the rest of R49.

## Out of scope

- The trust gate for a workspace's hooks and plugins: `f09/R38`.
- The records that report hook events and the plugin install record: `f01/R26` and F01's records.
- The tool servers a plugin declares and their connection: F11.
- What an agent type does once the Agent tool runs it: F12.
- The vendor's skill and plugin catalog tools and its web account: F14.
