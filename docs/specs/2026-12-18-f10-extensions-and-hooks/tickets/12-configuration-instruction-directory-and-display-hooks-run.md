---
id: f10-extensions-and-hooks/12
type: story
title: "Configuration, instruction, directory and display hooks run"
status: ready-for-agent
blocked_by: []
covers: [R19, R20]
areas: [hooks/environment-events]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: Configuration, instruction, directory and display hooks run

## Outcome

ConfigChange, InstructionsLoaded, CwdChanged, FileChanged and DirectoryAdded run on their changes, and MessageDisplay runs while an assistant message is shown. Demo path: edit a settings file in a running shell and read the ConfigChange hook log.

## Why

Nothing records the six events and Ryuzi runs none of them. No part of Ryuzi watches a settings file or a watched file in a running shell: the watch events of settings loading are withdrawn as internal (`f09-settings-and-policy` R48), so the detection that fires these hooks is this ticket's. Spec: f10-extensions-and-hooks R19, R20.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The loading of settings and instruction files, and `/add-dir` (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run through the probe harness (see Hints), when a hook is configured for each of ConfigChange, InstructionsLoaded, CwdChanged, FileChanged, DirectoryAdded and MessageDisplay, then each event's stdin, its exit-code and JSON effects and the notices it causes are recorded as a fixture beside the existing ones in `tests/fixtures/extensions/`. A case whose hook command starts a shell runs outside the command sandbox, as the harness rules say. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a change to a settings file, a load of an instruction file, a change of the working directory, a change to a watched file and `/add-dir`, then ConfigChange, InstructionsLoaded, CwdChanged, FileChanged and DirectoryAdded each run with the stdin the recording shows. A matcher selects ConfigChange by `source` (`user_settings`, `project_settings`, `local_settings`, `policy_settings` or `skills`), InstructionsLoaded by `load_reason`, DirectoryAdded by `source`, and FileChanged by the file names it lists. CwdChanged and FileChanged get `RYUZI_ENV_FILE` where the recording sets `CLAUDE_ENV_FILE` (ADR 0004), and an exit code 2 from ConfigChange blocks the change from the Session, as recorded. Verify: a test per event compares its fixture.
- [ ] AC3 Given an assistant message, then MessageDisplay runs while its text is displayed, with `turn_id`, `message_id`, `index`, `final` and `delta` (the newly completed lines), and a JSON `displayContent` replaces the delta on the screen only, as recorded. Verify: a test at AS2 compares the fixture.
- [ ] AC4 The ledger rows of R19, R20 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec, with a temporary profile and workspace for the file changes. A hook comes from the user's settings file or from a trusted workspace (ADR 0052).

## Scope

Owns: hooks/environment-events, and the detection of a change to a settings file or a watched file in a running shell.
Touches shared: none.
Out of scope: The loading of those files (F09, F07). The `register_repo_root` source of DirectoryAdded, which needs the control request of `f11-peer-and-control-protocols/40`, and the control request that changes the working folder, which that ticket also builds.

## Hints (may be stale)

The reference's description of each event, with its stdin keys, exit codes and matcher values, is under the event's name in `chunk-j0xdkw92.js` of the reference modules (search that one file). The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`. The skill folders already have a live watch (`apps/cli/src/adapters/input/tui/skills.rs`), which the `skills` source of ConfigChange can follow.

## Open questions

None.
