---
id: f10-extensions-and-hooks/20
type: story
title: "Print runs a skill or a custom command from the prompt"
status: ready-for-agent
blocked_by: []
covers: [R34, R45]
areas: [skills/slash-invocation]
size: M
risk: medium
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

Print mode runs no command, and the front matter of a command is not compared. Ryuzi reads `allowed-tools` as metadata today (ADR 0055), and ADR 0113 lets it grant. Spec: f10-extensions-and-hooks R34, R45, with ADR 0113.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The shell already builds the command tags and the base-directory line in `crates/ryuzi-engine/src/adapters/output/commands.rs`, and print mode does not call it.
Produces (exact, because 21 and 22 build on it):
- `-p "/<name> <arguments>"` runs a skill or a custom command
- `the grant of allowed-tools`: what the key of a command or skill lets run without a question, from its load to the end of its turn, and whether the folder's trust withholds it (ADR 0113). Both the typed name and the Skill tool use it.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/extensions/command-allowed-tools-and-model-print.json` holds print runs of slash prompts and of `allowed-tools` and `model` front matter, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given `tests/fixtures/extensions/slash-skill-and-command-print.json`, when `-p "/c10-skill alpha beta"` and `-p "/c10-cmd alpha beta"` run, then the first request's user message carries the same three texts as the recording. The first text is the attribution reminder. The second is the command tags (`<command-message>`, `<command-name>` and `<command-args>`, one per line, each line ending in LF). The third is the skill's body with `$ARGUMENTS` replaced, after the line `Base directory for this skill: <folder>` and a blank line, or for a command the body alone with no such line. The tags, the base-directory line and the replaced body are compared word for word, with `.claude` read as `.ryuzi` in the folder (ADR 0005). The attribution reminder is compared by the facts it carries and not by its words (ADR 0025, ADR 0079). Verify: a test at AS1 compares the fixture's `expected.skill` and `expected.command`.
- [ ] AC3 Given a command with `allowed-tools` and `model` in its front matter, when `-p "/<name> <arguments>"` runs, then the tools named in `allowed-tools` and the `model` act on the run as the AC1 recording shows. A `model` alias is resolved by the resolver that `--model` uses (ADR 0036), and this ticket adds no alias table. Verify: a test at AS1 compares the AC1 fixture. Its case `untrusted-allowed` is the difference of AC5 and is not compared for its tool results.
- [ ] AC4 The ledger rows of R34 and R45 in `ledger.md` cite the new tests and lose the print run and a command's front matter from their gaps. R34 keeps what 58 holds, and R45 what 59 holds. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC5 Given a folder that was never trusted and a project command with `allowed-tools: Bash(mkdir *)`, when `-p "/<name>"` runs and the Model calls `mkdir probe-a`, then the call is refused as it is without the key. stderr holds once `Ignoring 1 allowed-tools entry from .ryuzi/commands/<name>.md: this workspace has not been trusted. ...` with the remedy of ADR 0052, and the exit status is 0. The same holds for a project skill, typed or loaded by the Skill tool, and for a command of a plugin that only the project's settings enable. The same command in the user's own folder, and in the project once the folder is trusted, grants the call with no notice (ADR 0113). Verify: a test at AS1 for each case.
- [ ] AC6 Given a command with `allowed-tools: WebSearch` and no WebSearch allow rule, when the Model calls WebSearch, then the call is refused in print mode and no search is sent, also in a trusted folder (ADR 0113, ADR 0057). Verify: a test at AS1 with the loopback double of the search service at `RYUZI_EXA_URL`.
- [ ] AC7 Given a folder that was never trusted and a project command whose `model` belongs to another Provider, when it runs, then the request goes to the run's own Provider and Model, and stderr holds the notice of ADR 0006 with the key `model` and the command's file (ADR 0113). A `model` of the same Provider is used. Verify: a test at AS1 with two mock Providers.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests.

## Edge cases to pin

The case names are those of `command-allowed-tools-and-model-print.json`.

- A prompt with a space or other text before the `/` is a plain prompt (`spaces-around`, `mid-prompt`).
- The arguments are trimmed at both ends and kept inside, line breaks too (`inner-spaces`, `multiline-args`). Without arguments there is no `<command-args>` line (`no-args`). A body with no placeholder ends with a blank line and `ARGUMENTS: <text>` (`no-placeholder`).
- An unknown name does not stop the run. The request holds a reminder that the command did not run, then the prompt as typed, and the exit status is 0 (`unknown`). `/etc/hosts is a file` gets no reminder (`unknown-path`).
- A skill with `user-invocable: false` sends no request. The result says `This skill can only be invoked by Claude, not directly by users. Ask Claude to use the "<name>" skill for you.` with exit status 0 (`not-user-invocable`). `disable-model-invocation: true` does not stop a person (`model-invocation-disabled`).
- A command in a subfolder is `/<folder>:<name>` (`nested-folder`). A skill beats a project command of the same name, and the user's command beats the project's (`skill-and-command-same-name`, `user-and-project-same-name`).
- `allowed-tools` takes a comma list, a space list, a YAML list and a bare tool name (`allowed-comma`, `allowed-space-list`, `allowed-yaml-list`, `allowed-bare-bash`). An unknown name in the list is ignored (`allowed-unknown-tool`).
- The grant does not win over a deny rule, an ask rule or `--disallowedTools` (`allowed-vs-deny`, `allowed-vs-ask`, `allowed-vs-disallowed-flag`). It holds in `dontAsk` and `plan` mode and inside a sub-agent of the turn (`allowed-dontask`, `allowed-plan`, `allowed-not-inline`).
- The grant and the model are for the turn of the command. After `--continue` both are gone (`resume-after`, `resume-after-same-model`).
- `model` beats `--model` and holds for every request of the turn (`model-sonnet`). An unknown name is sent as written with a line on stderr (`model-unknown`). A model that `availableModels` leaves out is ignored (`model-allowlist`).
- The transcript holds the command tags as a user entry, the body as a meta user entry and a `command_permissions` attachment (`plain-cmd`, `allowed-one`).

## Scope

Owns: skills/slash-invocation.
Touches shared: none.
Out of scope: The placeholders and variables of a body (58), an inline shell command that fails and the run's exit status then (17), the shell's slash menu, which is delivered, the command table (F03), and the reminder that `--disable-slash-commands` adds (F03).

## Open questions

None.
