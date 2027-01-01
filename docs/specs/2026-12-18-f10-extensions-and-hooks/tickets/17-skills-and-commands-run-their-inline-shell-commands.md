---
id: f10-extensions-and-hooks/17
type: story
title: "Skills and commands run their inline shell commands"
status: ready-for-agent
blocked_by: [20]
covers: [R38]
areas: [skills/inline-shell]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: Skills and commands run their inline shell commands

## Outcome

Inline shell commands in a skill or a custom command run when it is invoked and their output replaces them, unless `disableSkillShellExecution` turns them off for user, project and plugin sources. Demo path: invoke a skill whose body holds one inline command and read the request.

## Why

Nothing records inline shell in a skill or command, and Ryuzi runs none. Spec: f10-extensions-and-hooks R38.

The changelog changed two things since 2.1.337. 2.1.348: in `claude -p` and piped runs, inline commands "that use piped arguments, beyond one plain word, are left for Claude to run; pass arguments you trust in the prompt instead". 2.1.346: `claude -p` with text or JSON output ends "with status 1, not 0, when a skill or custom command can't build its prompt, such as when its shell command fails".

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The Skill tool's load of a skill body in print mode, and the shell's `/<name>` for a skill or a custom command (existing).
- `-p "/<name> <arguments>"` runs a skill or a custom command (from 20)

Produces (exact, because 18, 77 and 78 build on it):
- `the inline shell step of a skill or command`: the one place in the code through which every inline command of a skill or custom command passes before it runs. It is given the command text, the name and the source of the skill or command, and whether the user or the Model invoked it. It returns the text that replaces the command, either the command's output or a refusal text, so that a hook can run before the command and stop it.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run through the probe harness (see Hints), when a skill and a custom command each hold an inline command, written as `` !`command` `` and as a fenced block that opens with three backticks and `!`, then the request that carries the expanded body is recorded as a fixture beside the existing ones in `tests/fixtures/extensions/`, once with a `Bash` allow rule for the command and once with no rule, and with `disableSkillShellExecution` true. Further cases: a command that ends with a status other than 0, one that is interrupted in the shell, and, in `-p "/<name> <arguments>"`, a command that fails with text, json and stream-json output, and arguments that come from stdin, as one plain word and as more. The case runs outside the command sandbox, because the comparator starts a shell, as the harness rules say. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a skill with an inline command, when the Model invokes it with the Skill tool in a print run, then the next request carries the command's output in the command's place in the skill's body, as recorded, with and without a rule that allows the command. Verify: a test at AS5 compares the fixture. It compares the body text and the `Base directory for this skill:` line verbatim, and any longer guidance sentence that the reference adds around them by the facts it carries, because that prose is Ryuzi's own wording (ADR 0025).
- [ ] AC3 Given a custom command with an inline command, when the user runs `/<name>` in the shell, then the request carries the command's output in its place, as recorded. Verify: a test at AS2 compares the fixture through the request to the mock Provider.
- [ ] AC4 Given `disableSkillShellExecution` true in the user settings, then no inline command of a skill from the user's folder, of a skill from the project's folder, of a skill from a plugin or of a custom command runs, and each is replaced by the recorded placeholder, which the reference's source gives as `[shell command execution disabled by policy]` (`chunk-apeq4vjx.js`, the constant `t0r`). Verify: a test per source compares the fixture.
- [ ] AC5 Given an inline command that fails or is interrupted, then the skill does not reach the Model with a hole in it: the error that the reference builds from `Shell command failed for pattern "<command>"` is shown or sent as recorded (chunk-apeq4vjx.js). Verify: a test at AS1 and one at AS2 compare the fixture.
- [ ] AC6 Given `-p "/<name>"` whose skill or command cannot build its prompt, then no request is sent, stdout and stderr equal the recording, and the run ends with status 1 with text and with json output. Verify: a test at AS1 for each output format.
- [ ] AC7 Given arguments that came through stdin and hold more than one plain word, when a print run expands an inline command that uses them, then the command does not run and its place holds a text that tells the Model that the command reads piped arguments and how to run it itself. With one plain word, or with arguments in the prompt, it runs. Verify: a test at AS1 for each case compares the recording by these facts, because the text is longer prose (ADR 0025), and looks for the command's effect.
- [ ] AC8 The ledger row of R38 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: versioned skill and command folders in a temporary profile and workspace, for the cases of the Skill tool. AS1 for a print run's own `/<name>` and its exit status. AS2 for the shell case of AC3 and an interrupted command.

## Scope

Owns: skills/inline-shell.
Touches shared: none.
Out of scope: The PreSkillShellCommand hook (18) and the permission rules of the commands (F08). The `shell` front matter key (21), and which settings file's `disableSkillShellExecution` wins: the user's over the project's since 2.1.353, which f09-settings-and-policy/35 builds. Whichever lands second reads the key through that ticket's reader.

## Hints (may be stale)

The reference's two patterns for an inline command are the constants `ZFr` (the fenced form) and `e0r` (the inline form, after a line start or a space) in `chunk-apeq4vjx.js` of the reference modules, which also holds the placeholders for the other refusals. The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`.

## Open questions

None.
