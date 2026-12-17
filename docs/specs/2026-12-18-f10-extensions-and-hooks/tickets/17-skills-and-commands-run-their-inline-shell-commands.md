---
id: f10-extensions-and-hooks/17
type: story
title: "Skills and commands run their inline shell commands"
status: ready-for-agent
blocked_by: []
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

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- `the inline shell step of a skill or command`

## Acceptance criteria

- [ ] AC1 The reference's behaviour for inline shell commands in a skill and in a custom command is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a skill with an inline command, when it is invoked, then the next request carries the command's output in its place, as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given a custom command with an inline command, then the same holds. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given `disableSkillShellExecution` for a user, a project and a plugin source, then no command runs and the recorded text stays. Verify: a test per source.
- [ ] AC5 The ledger row of R38 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: versioned skill and command folders in a temporary profile and workspace.

## Scope

Owns: skills/inline-shell.
Touches shared: none.
Out of scope: The PreSkillShellCommand hook (18) and the permission rules of the commands (F08).

## Open questions

None.
