# 0026. Read AGENTS.md where the comparator reads CLAUDE.md, and keep context commands' records out of history

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation, as an owner ruling
- Kind: parity for the instruction files (with the file name substituted), file mentions, `/compact`, and `/context` where the Provider counts tokens. Deliberate difference for the records of `/memory`, `/context` and `/compact`, and for `/context` where the Provider has no count endpoint.
- Deviates from reference: yes: the records of /memory, /context and /compact stay out of history, and /context estimates where the Provider has no count endpoint
- Spec: f07/R1; f07/R2; f07/R5; f07/R6; f07/R7; f07/R11; f07/R35; f07/R46
- Amends: 0005
- Amended by: 0043
- Superseded by: none

## Context

Source: D24 in the wave 5 report. It extends [ADR 0004](0004-own-profile-and-environment-namespace.md), [ADR 0007](0007-no-model-request-before-a-submitted-prompt.md) and [ADR 0013](0013-command-records-are-not-turns.md), and amends a consequence of [ADR 0005](0005-project-settings-under-ryuzi-directory.md).

[ADR 0001](0001-parity-contract.md) makes `AGENTS.md` Ryuzi's only project instruction file. ADR 0005 gives `CLAUDE.local.md` and `.claude/rules/` no counterpart. ADR 0007 says slash-command input never triggers a model request, and ADR 0013 covers only `/login` and `/model`. The workspace-context characterization's wave 5 fixtures are on `c07/w5-c07-instruction-files-and-context` (`2b17195`) and not yet on `main`. Wave 6 fixes the wording of two of them, the U+00A0 rows of `compact-120x40.json` and `memory-and-context-120x40.json`; the measurements stand. They record:

- **File names** (`instruction-files-print.json`, evidence `92eb33a5-f854-4a0f-bd16-fde1c0cbf277`). A workspace `CLAUDE.md` alone and an `AGENTS.md` alone give the same block, label and placement. With both, only `CLAUDE.md` is sent, and an `AGENTS.md` in the parent is not sent when the workspace has a `CLAUDE.md`. `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` removes `AGENTS.md` too. By static reading, the comparator reads `AGENTS.md` only when no `CLAUDE.md`, `.claude/CLAUDE.md` or `CLAUDE.local.md` exists on the walk.
- **The walk** (`ancestor-local-user-print.json`, evidence `4f25f667-5eee-4b0e-86f6-08871f62d087`). The sources load in the order user, parent, workspace, local, labelled user, project, project and local. The user file is `CLAUDE.md` in the profile directory, and an `AGENTS.md` there is not read. A child folder's file is not sent at start; after a Read in that folder, it follows the tool result as a reminder. `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` removes every source.
- **Imports and rules** (`imports-and-rules-print.json`, evidence `fef47f7f-ed6b-4bdc-a1fd-32b359dc12e0`). An `@path` line imports a file. The importing file is sent unchanged, and each imported file follows as its own source in order of appearance. Imports load to depth 4, and the file at depth 5 is not loaded. A missing target, an import in a code span, an import beyond depth 4 and a non-`.md` file in the rules folder are dropped without notice. `.claude/rules/**/*.md` load as project sources. Within one directory the order is `CLAUDE.md`, `.claude/CLAUDE.md`, rules, then `CLAUDE.local.md`. A rule with `paths` front matter is attached, without the front matter, after a Read of a matching file.
- **Added directories** (`environment-git-add-dir-print.json`, evidence `5ea4eda3-ec98-4a8a-a974-6ab334f578d7`). `--add-dir` does not read the added directory's `CLAUDE.md` or `AGENTS.md`. With `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD=1`, its `CLAUDE.md` is sent as a project source, and its `AGENTS.md` is not, because `CLAUDE.md` beside it takes precedence as in a workspace.
- **Mentions** (`file-mentions-print.json`, evidence `8b847778-7190-4023-91b2-2abf081d9a09`). `@..\outside.txt` attaches a file outside the workspace like a workspace file, with its absolute path. There is no prompt or notice, even in an untrusted workspace.
- **`/memory` and `/context`** (`memory-and-context-120x40.json`, evidence `e2a6ae34-a237-4015-a9b8-67ca9c51773d`). `/memory` sends nothing. `/context` sends concurrent `count_tokens` requests, 32 with five instruction files loaded and 28 with `AGENTS.md` alone, and no Messages request. One counts the conversation, which carries the `/memory` command record and its output. Ten count the system-prompt sections, one counts each instruction file with exactly that file's text, and the other 16 count a fixed probe text alone, with the tool set and with each of 14 tools.
- **`/compact`** (`compact-120x40.json`, evidence `4386c10c-cd58-41ab-8ee8-927a7fe0c736`). One streamed request goes to the active model, with the whole conversation, the tools and the bundled compaction instructions. The next request starts with the summary message, then an empty system-role message, the last reply before compaction, and a user message. That message holds the instructions reminder, the attribution reminder, the `/compact` records and the new prompt. The earlier turns and the reply's analysis section are not sent.

## Decision

**Instruction files: parity, with the file name substituted.**

- The user-level instructions file is `AGENTS.md` in Ryuzi's profile directory: `~/.ryuzi/AGENTS.md`, or that file under `RYUZI_CONFIG_DIR` (ADR 0004). It is the counterpart of the comparator's profile `CLAUDE.md`.
- Ryuzi reads `AGENTS.md`, `.ryuzi/AGENTS.md` and `AGENTS.local.md` where the comparator reads `CLAUDE.md`, `.claude/CLAUDE.md` and `CLAUDE.local.md`. It reads rules from `.ryuzi/rules/` where the comparator reads `.claude/rules/` (ADR 0005).
- The walk, the order and labels, the child folder's file after a Read, the `@path` import syntax with its depth limit and silent drops, rules with `paths` front matter, and the placement in the request follow the comparator.
- The comparator's fallback from `CLAUDE.md` to `AGENTS.md` has no separate counterpart, because `AGENTS.md` is already Ryuzi's primary name. Where a directory holds both, the comparator sends `CLAUDE.md` and Ryuzi sends `AGENTS.md`. Ryuzi never reads `CLAUDE.md`, `CLAUDE.local.md` or `.claude/` (ADR 0001, ADR 0005).
- ADR 0004's mapping gains two names, with the file name substituted. `CLAUDE_CODE_DISABLE_CLAUDE_MDS` becomes `RYUZI_DISABLE_AGENTS_MDS`. `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD` becomes `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD`; with it set, Ryuzi reads an added directory's `AGENTS.md` where the comparator reads its `CLAUDE.md`.

**Mentions: parity.** A prompt mention of a file outside the workspace is attached as the comparator attaches it.

**Context commands.**

- `/compact` sends its model request to the selected Provider. What is sent after compaction follows the comparator (parity), except the command records below. The compaction instructions and the summary message's fixed wording are prose sent to the Provider, so Ryuzi writes its own ([ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md)).
- `/context` counts tokens through the Provider's token-count endpoint where the Provider has one: the Anthropic Messages `count_tokens` endpoint. Otherwise Ryuzi counts with a local estimate, and the view labels the figures as an estimate (deliberate difference).
- ADR 0007 sends no model request before an explicitly submitted prompt, and none from slash-command input. That rule does not cover commands whose purpose is a request: `/compact`'s model request and `/context`'s token counting. Submitting one of them is the explicit request, even before any prompt. A lone `/`, a command still being typed and every other command still send nothing.
- `/compact`'s request and `/context`'s count of the conversation carry Session content. The design's history dispatch rule applies to each, and neither releases a first-transfer restriction ([design](../specs/2026-12-17-product-parity/spec.md#routing-access-and-consent)).

**Command records: deliberate difference.** The records of `/memory`, `/context` and `/compact` (the caveat, the command and its output) are command records under ADR 0013. They appear in the transcript, are stored as non-turn events, and are never sent to the Provider as history: not in later Messages requests and not in `/context`'s counts. The compaction summary itself is content, and Ryuzi sends it as the comparator does.

Rationale: users moving from the comparator keep their instruction layout under Ryuzi's own file name, and the walk and import rules decide which text reaches the Provider. Those rules are therefore part of the contract. `/compact` and `/context` exist to make a request, so only the user's explicit command may start one, and only to the Provider the user selected. A Provider without a count endpoint can still show a useful view if the figures say they are estimates. The command records describe the user's interaction with Ryuzi, not the conversation ([glossary](../../GLOSSARY.md)), as ADR 0013 already holds for `/login` and `/model`.

**Amended 2027-01-01 (the profile's folder).** The comparator reads rules from the `rules` folder of its profile as user sources. Ryuzi reads `rules/` in its own profile folder in the same way: `~/.ryuzi/rules/`, or that folder under `RYUZI_CONFIG_DIR`. Since the comparator's 2.1.347 a profile that is set to another folder replaces the one in the home folder. So with `RYUZI_CONFIG_DIR` set Ryuzi reads nothing of `~/.ryuzi`, also when the walk of a Workspace below the home folder passes it. `CLAUDE_CODE_NEW_INIT` is `RYUZI_NEW_INIT` (ADR 0004).

## Options not chosen

None recorded.

## Consequences

- `AGENTS.md` stays Ryuzi's only instruction file name. `AGENTS.local.md`, `.ryuzi/AGENTS.md` and `.ryuzi/rules/` are its local, alternate and rules counterparts. ADR 0005's consequence that these sources have no `.ryuzi/` counterpart is amended.
- The `/memory` rows name Ryuzi's files where the comparator names its own, such as `~/.ryuzi/AGENTS.md` for the user instructions.
- `/context`'s figure for messages, and the conversation in each `/compact` request, differ from the comparator's by the command records Ryuzi does not send.
- Importing a file outside the working directory, fenced code, absolute and `~` import paths and import cycles are static reading only, and need fixtures before an implementation clears them. The workspace-context characterization's wave 8 fixture [import paths, code and cycles](../../tests/fixtures/context/import-paths-and-cycles-print.json) now records them, and [ADR 0043](0043-approve-external-imports-as-the-comparator-does.md) (D41) gives the approval of imports from outside the workspace its Ryuzi counterpart, `hasAgentsMdExternalIncludesApproved`.
- Owner confirmation, 2026-12-09, under delegation (wave 8 report): a child folder's `AGENTS.md` takes the shape of the comparator's child `CLAUDE.md`. After a Read in that folder it follows the `tool_result` as a reminder block in the same user message, and the terminal draws `⎿  Loaded child\AGENTS.md` under the Read row. That is the "child folder's file after a Read" above, with the file name substituted. The comparator's own `AGENTS.md` comes from a built-in fallback plugin, which sends a separate system-role hook message and draws no `Loaded` row. This decision gives that fallback no separate counterpart, so its shape is not Ryuzi's ([interactive instruction layouts](../../tests/fixtures/context/interactive-instruction-layouts-120x40.json), evidence `61d76d54-372c-45d8-9f7a-84536634d4bd`).
- The workspace-context ticket and the memory-and-compact ticket follow this decision. They clear against the workspace-context characterization's fixtures once those are integrated, and links to the fixtures are added then.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
