---
id: f09-settings-and-policy/15
type: story
title: "A permission message names the allow rule and honours the hide variable"
status: ready-for-agent
blocked_by: []
covers: [R21]
areas: [permissions/hint]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: A permission message names the allow rule and honours the hide variable

## Outcome

The message that asks for permission to load a skill names the allow rule `Skill(<name>)` and the local settings file `.ryuzi/settings.local.json`, unless `RYUZI_HIDE_SETTINGS_HINT` is set. Demo path: in print mode, call a skill that declares `allowed-tools`, read the denial that goes back to the Model, then set the variable and read it again.

## Why

The reference writes this hint in one place: the Skill tool's ask message (`chunk-zd8df33b.js`), where `Execute skill: <name>` is followed by `. The user can add the allow rule Skill(<name>) to .claude/settings.local.json to let it run without asking.` `CLAUDE_CODE_HIDE_SETTINGS_HINT` turns the sentence off (`b3n` in `chunk-7azygd57.js`). Case `sk-allowed-tools` of `skill-tool-print.json` records the denial `Execute skill: probe-skill.` followed by a space and 111 characters that name `Skill(probe-skill)` and `.claude/settings.local.json`, but it does not keep the text. Ryuzi's denial ends with a sentence of its own that names neither the rule nor the file, and no variable hides anything. Spec: f09-settings-and-policy R21.

ADR 0025 does not make this sentence Ryuzi's own wording. The ADR keeps the short functional texts of `tool_result` and `tool_use_error` as they are and changes only the product identity (ADR 0003). Its own example is the 190-character sentence `mkdir in '{ws}\marker' needs approval. … and Claude Code asks before a shell command creates, changes or removes files there.` What it does not copy is the longer descriptive prose of tool descriptions and the system prompt. The hint is a sentence in a tool result, 111 characters long, so it keeps its words. The sentence names no product, so only `.claude` becomes `.ryuzi` (ADR 0005).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's Skill ask message is recorded as a new fixture under `tests/fixtures/settings/`, in print mode and on conhost against the mock Provider on loopback, with no real credential (the recording sets `CLAUDE_CODE_HIDE_SETTINGS_HINT=1`, and Ryuzi's test sets `RYUZI_HIDE_SETTINGS_HINT`, ADR 0004). The fixture keeps the full text of each message, and the cases are: the skill `probe-skill` with `allowed-tools: Bash(echo *)` with and without the variable; the same with an ask rule `Skill(probe-skill)` in the user file; the same with `--setting-sources user,project`; a skill whose name has a character outside `[\w.-]` and `:`; and the skill's permission prompt in the shell with and without the variable. Verify: manual: the fixture exists, its text for the default case equals `Execute skill: probe-skill. The user can add the allow rule Skill(probe-skill) to .claude/settings.local.json to let it run without asking.`, and the pull request names the recording steps and the reference build used (2.1.337, pinned).
- [ ] AC2 Given the skill `probe-skill` with `allowed-tools: Bash(echo *)` and no variable, when a print run calls it and nobody can be asked, then the result sent to the Model is an `is_error` result with the text `Execute skill: probe-skill. The user can add the allow rule Skill(probe-skill) to .ryuzi/settings.local.json to let it run without asking.` Given `RYUZI_HIDE_SETTINGS_HINT=1`, an ask rule for the skill, `--setting-sources user,project`, or a name outside the allowed characters, then the result is the text of the matching recorded case, which by the source carries no hint. Verify: a test at the print seam compares each case's tool result with the fixture after `.claude` becomes `.ryuzi`. The existing test `sk_allowed_tools` in `apps/cli/tests/tool_loop.rs`, which asserts only that some guidance follows, is changed to compare the whole text.
- [ ] AC3 Given the shell's prompt for the same skill, then its rows equal AC1's recording of the prompt with and without the variable, after the product name and the settings folder take Ryuzi's names (ADR 0003, ADR 0005). Verify: a test at the shell seam compares the fixture.
- [ ] AC4 The ledger row of R21 in `ledger.md` reads `delivered`, names the new tests in its proof cell, has no gap text and keeps `f09-settings-and-policy/15` in its ticket cell. Verify: read the row; `make docs-check` prints no failure for the family folder, and `make docs-index` has been run and its `index.md` committed.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Edge cases to pin

- Without the hint the message is `Execute skill: <name>` alone in the reference, so Ryuzi's own sentence that explains why the skill cannot load without a person (`This skill declares tools of its own, so a person has to approve loading it, and nobody can be asked here.`) goes, in the default case too: the recorded text decides.
- A managed `allowManagedPermissionRulesOnly` also removes the hint in the source. No recording covers it, so it is left to f09-settings-and-policy/29, which reads that key.

## Scope

Owns: permissions/hint.
Touches shared: the reader of `RYUZI_HIDE_SETTINGS_HINT`, which f02-terminal-interaction/32 also needs for the footer. The ticket that lands second reuses the reader of the first. The reference also turns the hint off for hosted entrypoints, which Ryuzi does not have.
Out of scope: the prompts themselves (F08).

## Hints (may be stale)

The denial text is built by `denial_text` (`Denial::Skill`) in `crates/ryuzi-engine/src/application/tools.rs`. The reference adds its sentence only when a plain skill name matches `^(?!skill:|args:)[\w.-]+(?::[\w.-]+)*$`, the hint is not hidden, the local settings source is on, no managed rules-only policy is set and no ask rule matched, so AC1's recording is the contract.

## Open questions

None.
