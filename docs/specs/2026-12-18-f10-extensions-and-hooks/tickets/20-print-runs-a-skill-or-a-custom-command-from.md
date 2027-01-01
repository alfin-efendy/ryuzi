---
id: f10-extensions-and-hooks/20
type: story
title: "Print runs a skill or a custom command from the prompt"
status: ready-for-agent
blocked_by: []
covers: [R34, R45]
areas: [skills/slash-invocation]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: Print runs a skill or a custom command from the prompt

## Outcome

`-p "/<name> <arguments>"` runs a skill or a custom command, and a command's `allowed-tools` and `model` front matter are compared with the reference. Demo path: run `ryuzi -p "/name arg"` and read the request.

## Why

Print mode runs no command, and the front matter of a command is not compared. Spec: f10-extensions-and-hooks R34, R45.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The shell already builds the command tags and the base-directory line in `crates/ryuzi-engine/src/adapters/output/commands.rs`, and print mode does not call it.
Produces (exact, because 21 and 22 build on it):
- `-p "/<name> <arguments>"` runs a skill or a custom command

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a custom command whose front matter holds `allowed-tools` and `model` is recorded as a fixture beside the existing ones, in `-p "/<name> <arguments>"` runs. The recording is made through the stock harness under the rules of its `TASK-HEADER.md` (print mode, a loopback mock Provider, no sign-in). A case in which an allowed Bash call starts the reference's shell is run outside the command sandbox, as that file says. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `tests/fixtures/extensions/slash-skill-and-command-print.json`, when `-p "/c10-skill alpha beta"` and `-p "/c10-cmd alpha beta"` run, then the first request's user message carries the same three texts as the recording. The first text is the attribution reminder. The second is the command tags (`<command-message>`, `<command-name>` and `<command-args>`, one per line, each line ending in LF). The third is the skill's body with `$ARGUMENTS` replaced, after the line `Base directory for this skill: <folder>` and a blank line, or for a command the body alone with no such line. The tags, the base-directory line and the replaced body are compared word for word, with `.claude` read as `.ryuzi` in the folder (ADR 0005). The attribution reminder is compared by the facts it carries and not by its words (ADR 0025, ADR 0079). Verify: a test at AS1 compares the fixture's `expected.skill` and `expected.command`.
- [ ] AC3 Given a command with `allowed-tools` and `model` in its front matter, when `-p "/<name> <arguments>"` runs, then the tools named in `allowed-tools` and the `model` act on the run as the AC1 recording shows. A `model` alias is resolved by the resolver that `--model` uses (ADR 0036), and this ticket adds no alias table. Verify: a test at AS1 compares the AC1 fixture.
- [ ] AC4 The ledger rows of R34 and R45 in `ledger.md` cite the new tests and lose the print run and a command's front matter from their gaps. R34 keeps what 58 holds, and R45 what 59 holds. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests.

## Scope

Owns: skills/slash-invocation.
Touches shared: none.
Out of scope: The placeholders and variables of a body (58), an inline shell command that fails and the run's exit status then (17), the shell's slash menu, which is delivered, the command table (F03), and the reminder that `--disable-slash-commands` adds (F03).

## Open questions

None.
