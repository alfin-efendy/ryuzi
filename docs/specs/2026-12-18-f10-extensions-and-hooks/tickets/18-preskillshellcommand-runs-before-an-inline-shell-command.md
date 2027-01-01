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

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run through the probe harness (see Hints), when a skill with an inline command has a PreSkillShellCommand hook, then the hook's stdin, its exit-code and JSON effects, and the notices and replacement text they cause are recorded as a fixture beside the existing ones in `tests/fixtures/extensions/`, with a hook that passes, one that exits 2, one that exits with another code, and one that answers with each `permissionDecision` (`allow`, `deny`, `ask` and `defer`) and with `updatedInput`. The case runs outside the command sandbox, because the comparator starts a shell, as the harness rules say. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a skill with an inline command and a PreSkillShellCommand hook, then the hook runs before the command with the stdin the recording shows (the reference describes `tool_name`, `tool_input` with the `command`, `command_name`, `command_source` and `invoked_by`), and a matcher selects it by the tool name, as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given a hook that blocks, by exit code 2 or by a JSON denial, then the command does not run and its place in the body holds the recorded text, which the reference's source builds as `[not run: blocked by hook: <reason>]` (`[not run: blocked by hook]` without a reason). Given `ask` or `defer`, then it blocks too, with the reason that ends in `the hook asked for approval, which a skill can't wait for`, and given `updatedInput`, with `the hook changed the command, which isn't supported here` (chunk-aybx9gr0.js). Given a hook that exits with another code, then stderr is shown to the user and the command runs. Verify: a test at AS5 per case compares the fixture. The reason text the hook prints is data and is compared verbatim.
- [ ] AC4 The ledger row of R21 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a versioned skill folder in a temporary profile and workspace. A hook comes from the user's settings file or from a trusted workspace (ADR 0052).

## Scope

Owns: hooks/skill-shell.
Touches shared: none.
Out of scope: The inline shell itself (17).

## Hints (may be stale)

The reference's description of the event is under `PreSkillShellCommand` in `chunk-j0xdkw92.js` of the reference modules, and the code that builds its stdin and the replacement text is the function `wRn` and the class `ERn` in `chunk-apeq4vjx.js` (search those files one at a time). The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`.

## Open questions

None.
