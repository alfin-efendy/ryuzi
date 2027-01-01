---
id: f10-extensions-and-hooks/58
type: story
title: "A skill's body replaces its placeholders, names and variables"
status: ready-for-agent
blocked_by: []
covers: [R34, R35]
areas: [skills/placeholders]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 58: A skill's body replaces its placeholders, names and variables

## Outcome

The body of a skill or a custom command can take its arguments by number and by name, keeps a price such as `$20`, and finds its own folder by a variable. Demo path: invoke a skill that runs a script by `${RYUZI_SKILL_DIR}` and read the request.

## Why

Three things are missing or wrong in `substitute_arguments` of `crates/ryuzi-engine/src/adapters/output/commands.rs`. Spec: f10-extensions-and-hooks R34, R35.

- **Variables.** The reference replaces `${CLAUDE_SKILL_DIR}`, `${CLAUDE_SESSION_ID}` and `${CLAUDE_EFFORT}` in the body, and the project's and the plugin's folders too (chunk-apeq4vjx.js, `hTt`). Ryuzi replaces none, so a skill that starts its own script by that variable fails.
- **Names.** Front matter `arguments` names the words, and `$name` takes them (chunk-pahkf1dq.js, "typed variant of argument-hint"). Ryuzi ignores the key. `\$` keeps a placeholder as written.
- **Numbers.** The changelog says for 2.1.347: "`$N` is now one digit, so use `$ARGUMENTS[10]` for later ones", so that `$20` is not overwritten, and a `$N` "written after one or two capitals, such as `ID$1`" stays as written. Ryuzi takes any number of digits after any letter, as 2.1.337 did.

## Interfaces

Consumes (exists at this ticket's base):
- The expansion of a skill or a custom command, in the Skill tool and in the shell's `/<name>` (existing).
Produces:
- Nothing that another ticket builds on. A print run's `/<name>` (20) uses the same expansion.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode, when a skill, a custom command and a plugin's skill are expanded, then the text that the Model gets is recorded for: `$0`, `$1`, `$9`, `$10`, `$20`, `$ARGUMENTS[10]`, `ID$1`, `USD$1`, `x$1`, `a$1b`, `$1.50` and `\$1`, with one, with two and with twelve arguments; `arguments` in the front matter as a text and as a list, with `$name`, a name that is the beginning of another, and a missing argument; and `${CLAUDE_SKILL_DIR}`, `${CLAUDE_PROJECT_DIR}`, `${CLAUDE_SESSION_ID}`, `${CLAUDE_EFFORT}`, `${CLAUDE_PLUGIN_ROOT}` and `${CLAUDE_PLUGIN_DATA}` in the body and in `allowed-tools`. Verify: the new fixture tests/fixtures/extensions/skill-placeholders-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each text with a number, then the expansion equals the fixture: a number of one digit is a placeholder, `$20` and `ID$1` stay as written, and `$ARGUMENTS[10]` is the eleventh word. Verify: the unit tests of the expansion hold every recorded text, and `argument_substitutions_use_zero_based_words_and_the_original_whole_input` still passes.
- [ ] AC3 Given `arguments` in the front matter, then `$name` is replaced by the word in its place, the menu's hint is as recorded, and a missing word gives the recorded text. Verify: a test at AS1 compares the fixture.
- [ ] AC4 Given `\$1` or `\$name`, then the placeholder stays as written, with or without the backslash as the fixture has it. Verify: a unit test for each.
- [ ] AC5 Given `${RYUZI_SKILL_DIR}`, `${RYUZI_PROJECT_DIR}`, `${RYUZI_SESSION_ID}` and `${RYUZI_EFFORT}` in a body (ADR 0004), then each is replaced as recorded, with the path's spelling of the fixture. Given a skill or a command of a plugin, then the `CLAUDE_` names of these four and of the plugin's two folders are replaced too, so that an existing plugin runs unchanged (ADR 0046, as amended 2027-01-01). In a user's or a project's own file a `CLAUDE_` name stays as written. Verify: a test at AS5 with a plugin and one at AS1 with a project skill.
- [ ] AC6 Given `${RYUZI_SKILL_DIR}` in `allowed-tools`, then a Bash call of a script in that folder runs without a rule, as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC7 The ledger rows of R34 and R35 cite the new fixture and tests and lose placeholders, names and variables from their gaps. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 and AS5 of the root spec: print runs with skill, command and plugin folders in a temporary profile, observed through the request.

## Edge cases to pin

- An argument that itself holds `$1` or `${RYUZI_SKILL_DIR}` is put in as it is and not expanded again.
- A variable whose value is not known, such as the effort of a Model without one, gives the recorded text.

## Scope

Owns: skills/placeholders.
Touches shared: none.
Out of scope: `${user_config.<option>}` (68), the inline shell of a skill (17) and the other front matter keys (21).

## Open questions

None.
