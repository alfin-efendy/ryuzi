---
id: f03-command-and-mention-discovery/05
type: story
title: "User and project commands match their recordings, clashes and front matter included"
status: ready-for-agent
blocked_by: []
covers: [R1, R12, R13, R14]
areas: [discovery/contributed-commands]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: User and project commands match their recordings, clashes and front matter included

## Outcome

User and project commands and skills are listed, chosen and run as recorded, the clashes of a project command with a built-in command, a bundled skill and a user skill resolve as the comparator resolves them, and a name may hold letters of any script. Demo path: put commands in the user and project folders and compare the menu with `tests/fixtures/discovery/contributed-commands-120x40.json`.

## Why

Rows R12 and R13 are partial: the skills menu rows, the typed and run commands and the project command's clashes are not compared or not measured. Row R14 is delivered (the tests that compare `tests/fixtures/discovery/descriptions-yaml-120x40.json` and `front-matter-nesting-120x40.json` are in its ledger proof), so this ticket only keeps it true. Two entries of the changelog change what the recordings of 2.1.337 show. 2.1.352: "Fixed the `/` menu closing when typing a command or skill name with accented, Japanese, Chinese, Korean or Cyrillic letters". Ryuzi copied the old rule: `is_name` in `crates/ryuzi-engine/src/domain/command.rs` takes ASCII letters only. 2.1.346: "Fixed picking a built-in command such as `/login` in the `/` menu running a skill of the same name". Spec: f03-command-and-mention-discovery R1, R12, R13, R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). Among them the tests that already compare the two YAML recordings of R14.
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/skills-120x40.json`, when its menu steps are replayed, then the rows (user and project skills with ` (user)` and ` (project)`, the first-body-line fallback, the hint after Tab, and `No commands match` for `user-invocable: false`) equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/discovery/contributed-commands-120x40.json` and its 80x24 sibling, when their launches `/help typed and run`, `/simplify typed and run` and `/probe-dup typed and run` are replayed, then the cells equal the recordings, and the mock Provider receives the Turn's request. The recorded session-naming requests are not compared: under ADR 0007 a title request goes out only after a submitted prompt and only when the Provider has a helper model configured. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC3 The comparator's resolution of a project command whose name is also a built-in command, a bundled skill or a user skill is recorded as a new fixture under `tests/fixtures/discovery/`: the menu rows for the name, the entry Tab completes, and the command that runs. It also records a user skill and a project skill named `login`, with the built-in entry picked in the menu, the skill's entry picked and the name typed in full, and commands named `résumé`, `отчёт`, `要約` and `요약`, filtered by their first letters, completed with Tab and run. Verify: manual: the fixture exists in the form of the other discovery fixtures, and the pull request names the recording steps and the reference build 2.1.358. The recording is made only through the harness whose rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` (print mode or a terminal, on loopback, no sign-in, nothing read from the user's home).
- [ ] AC4 Given the fixture of AC3, when Ryuzi lists and runs the same names, then the entries and the command that runs equal the recording. The clash with a bundled skill is compared with `/debug`, `/batch` and `/loop`, which Ryuzi ships. Verify: a test at the terminal seam compares the fixture.
- [ ] AC5 The ledger rows of R12 and R13 have the state `delivered` with the new tests as proof, and the row of R1 loses the part about the letters of a name. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC6 Given the built-in entry picked in the menu beside a skill of its name, then the built-in command runs, and the skill does not. Verify: a test at the terminal seam compares the fixture.
- [ ] AC7 Given a command whose name holds letters of another script or accents, then the menu stays open while the name is typed, filters by it, and Tab and Enter act as recorded. A path such as `/usr/bin` still opens nothing. Verify: a test at the terminal seam compares the fixture, and `only_a_word_of_name_characters_after_the_slash_opens_the_menu` takes the new rule.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent before a prompt is submitted (ADR 0007).

Folders: the recordings write the comparator's `.claude/commands/` and `.claude/skills/`. Ryuzi's tests write the profile's `commands/` and `skills/` (ADR 0004) and the project's `.ryuzi/commands/` and `.ryuzi/skills/` (ADR 0005).

What a replay cannot compare, by decision:
- The bundled prompt commands that Ryuzi does not ship: `/claude-api` for good (ADR 0109), and the others until f10-extensions-and-hooks/25 and the tickets after it have built them. The test takes the set from Ryuzi's own command table, so that a command that ships later joins the comparison by itself. The replay leaves their entries out of the recorded list. `/debug`, `/batch`, `/loop` and `/deep-research`, which Ryuzi ships, stay in it and are compared by name, hint and place. Their descriptions are not compared: the fixtures hold them as `{bundledSkillDescription '/name'}`, because ADR 0025 makes bundled prompt text Ryuzi's own.
- The `/connect` entry, which only Ryuzi lists (F04), is left out of the observed rows.
- The placeholders `{productName}`, `{assistantName}`, `{activeModelLabel}` and `{instructionsFile}` are read as Ryuzi's names (ADR 0001, ADR 0003, ADR 0018).
- The footer row, because Ryuzi has no auto mode (ADR 0025) and draws the footer of its default mode (`tests/fixtures/authorization/mode-cycle-no-auto-120x40.json`).
- What a run command sends in its request (`<command-message>` and the body): F10.

Guard, not a criterion: the tests of R14 named in the ledger keep passing.

## Scope

Owns: discovery/contributed-commands.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: loading skills and plugins and what a contributed command sends (F10), a plugin command's clash with a user command and an agent's clash with a built-in agent (unmeasured, not in the spec).

## Hints (may be stale)

The front matter parser is `crates/ryuzi-engine/src/adapters/output/front_matter.rs`; the loader is `crates/ryuzi-engine/src/adapters/output/commands.rs`.

## Open questions

None.
