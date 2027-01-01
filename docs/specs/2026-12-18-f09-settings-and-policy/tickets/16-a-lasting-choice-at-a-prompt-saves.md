---
id: f09-settings-and-policy/16
type: story
title: "A lasting choice at a prompt saves its rule as recorded"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [permissions/save-rule]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: A lasting choice at a prompt saves its rule as recorded

## Outcome

A lasting choice at a Bash prompt saves its rule to the local settings file as the recording shows. This holds when the working folder's path is 161 characters or more, when the local file holds a `permissions` or `permissions.allow` of another shape, and when the file's keys are out of the schema's order. Demo path: seed the local file, answer the prompt with its lasting choice, and compare the file with the recording.

## Why

Four parts of the save are unmeasured. The reference replaces the folder choice by a rule input when the folder is 161 characters or more (case `folder161` of `prompt-choice-wrap-120x40-80x24.json`), and the file that the lasting choice then writes is not recorded. Ryuzi refuses a local file whose `permissions` or `permissions.allow` is not an object or a list, and the reference's behaviour is not recorded. The key order that a prompt's save leaves is not recorded either: Ryuzi keeps the file's own order there (`Order::Kept`) and orders the panel's saves as the reference does. Spec: f09-settings-and-policy R22.

The gap of R22 names one more part: the rule that a prompt offers for a command behind assignments and behind a wrapper. Ryuzi reads it from the source (`a_rule_behind_assignments_keeps_them_and_the_commands_own_prefix` and the tests beside it). One assignment before a one-word command is recorded, the rest is not. Ryuzi offers no rule where the reference's rule would allow any command behind the wrapper (`env A=x *`, `timeout 5 *`). That is a deliberate difference, and it stays.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The save of an empty local file is recorded in `bash-repeat-approval-120x40.json` and delivered.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's file after a lasting choice is recorded as a new fixture under `tests/fixtures/settings/`, interactively on conhost at 120x40 against the mock Provider on loopback, with no real credential. The recording sets the comparator's names (ADR 0004). The cases are:
  - the Bash prompt for `mkdir -p <folder>/marker` where the folder's path is 161 characters or more, with the rule input kept as offered and Enter;
  - a local file `{"permissions": "x"}`, and a local file `{"permissions": {"allow": "Bash(ls)"}}`, each followed by the lasting choice of a two-word command;
  - a local file whose keys are out of the schema's order, such as `model`, then `permissions` with `deny` before `allow`, then `env`, followed by the same lasting choice;
  - the prompt and the saved rule for `A=1 B=2 make x`, `A=1`, `timeout 5 make x`, `nice -n 5 make x`, `time make x` and `env A=x make x`, and whether the same command asks again.
  Each case records the file's bytes after the choice, any warning in the shell, and whether the Turn ran the command. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used (2.1.358).
- [ ] AC2 Given each case of AC1, when the lasting choice is made in Ryuzi's shell, then the local file `.ryuzi/settings.local.json` equals the recorded bytes (two-space JSON with a final LF), the shell's warnings equal the recorded ones with Ryuzi's names, and the Turn runs or refuses the command as recorded. Verify: a test at the shell seam presses the keys, then reads the file after the run, and compares the fixture.
- [ ] AC3 Given each command behind an assignment or a wrapper, then the offered rule and the saved one equal the recording, except where Ryuzi offers none for the reason in Why, and a saved rule allows the command that was asked about. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 The ledger row of R22 in `ledger.md` reads `delivered`, names the new tests in its proof cell, has no gap text, names the deliberate difference and keeps `f09-settings-and-policy/16` in its ticket cell. Verify: read the row; `make docs-check` prints no failure for the family folder, and `make docs-index` has been run and its `index.md` committed.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out. The local file is read after the run (AS4). A print run cannot take a lasting choice, so there is no print case.

## Edge cases to pin

- A rule that is already in the local file is not added twice (delivered by `a_saved_rule_joins_the_local_allow_rules_once`, which stays as a guard).

## Scope

Owns: permissions/save-rule.
Touches shared: the settings writer in `crates/ryuzi-engine/src/adapters/output/settings.rs` (`Order`), which 09 also changes for nested objects. A conflict is a few lines.
Out of scope: the panel's adds (18), the order of nested objects beyond `permissions` (09), and folder choices, which grant the folder for the Session and write no file (`grant-outside-and-repeat-120x40.json`).

## Hints (may be stale)

The existing tests are `choice_two_saves_the_measured_two_word_bash_prefix` in `apps/cli/src/adapters/input/tui/tests.rs` and `a_folder_over_160_characters_is_offered_as_a_rule` in `crates/ryuzi-engine/src/application/tools.rs`, whose limit comes from `prompt-choice-wrap-120x40-80x24.json`. The ledger's gap says "outside folder", but case `folder161` runs inside the working directories.

## Open questions

None.
