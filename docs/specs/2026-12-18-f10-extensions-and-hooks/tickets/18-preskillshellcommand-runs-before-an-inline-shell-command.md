---
id: f10-extensions-and-hooks/18
type: story
title: "PreSkillShellCommand runs before an inline shell command"
status: ready-for-agent
blocked_by: [17]
covers: [R21]
areas: [hooks/skill-shell]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: PreSkillShellCommand runs before an inline shell command

## Outcome

PreSkillShellCommand runs before a skill's inline shell command runs. Demo path: invoke a skill with an inline command and a PreSkillShellCommand hook and read the hook log.

## Why

Nothing records PreSkillShellCommand, and Ryuzi has no inline skill shell until 17 builds it. Spec: f10-extensions-and-hooks R21.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- `the inline shell step of a skill or command` (from 17)
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for PreSkillShellCommand is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a skill with an inline command and a PreSkillShellCommand hook, then the hook runs before the command with the recorded stdin. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given a hook that blocks, then the command does not run. Verify: a test at AS5.
- [ ] AC4 The ledger row of R21 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a versioned skill folder in a temporary profile and workspace.

## Scope

Owns: hooks/skill-shell.
Touches shared: none.
Out of scope: The inline shell itself (17).

## Open questions

None.
