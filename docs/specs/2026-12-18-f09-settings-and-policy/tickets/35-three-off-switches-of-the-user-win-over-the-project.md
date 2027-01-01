---
id: f09-settings-and-policy/35
type: story
title: "Three switches of the user's settings win over the project's"
status: ready-for-agent
blocked_by: []
covers: [R3]
areas: [settings/user-switches]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: Three switches of the user's settings win over the project's

## Outcome

`disableAllHooks`, `disableSkillShellExecution` and `"skipWebFetchPreflight": false` in the user settings win over the project's `.ryuzi/settings.json`, and not over the local file. Demo path: set `disableAllHooks` to true in the user file and to false in the project file, and see that no hook runs.

## Why

2.1.353 changed the precedence of these three keys: a user's choice for the safer side can no longer be undone by a file that comes with a repository. Everywhere else the later source wins (R3). Ryuzi takes the value of the last file that sets it (`crates/ryuzi-engine/src/adapters/output/hooks.rs`, and the reading of `disableAllHooks` in `crates/ryuzi-engine/src/adapters/output/settings.rs`). Spec: f09-settings-and-policy R3.

Of the three, Ryuzi acts on `disableAllHooks` today. `disableSkillShellExecution` comes with f10-extensions-and-hooks/17, and `skipWebFetchPreflight` has nothing to switch off ([ADR 0042](../../../adr/0042-fetch-without-the-hosted-domain-check.md)).

## Interfaces

Consumes (exists at this ticket's base):
- The user, project and local settings files and their order (existing).
Produces (exact, because other families read the keys through it):
- One reader that gives the value in force of a key whose user setting wins over the project's.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/settings/user-switches-over-project-print.json: `disableAllHooks` and `disableSkillShellExecution` at true and at false in the user file against the other value in the project file, in the local file and in `--settings`, in a trusted workspace, with a hook and a skill that each write a file. Each case records whether they ran. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given each case of `disableAllHooks`, then the hooks and the status line command run or stay off as recorded. Verify: a test at the print seam compares the fixture, and one at the shell seam for the status line.
- [ ] AC3 Given `disableSkillShellExecution`, then the reader gives the value of the recording. When f10-extensions-and-hooks/17 is done, a skill's command runs or not by it. Verify: a unit test of the reader, and a test at the print seam once 17 is done.
- [ ] AC4 Given any other key, then the later source wins as before. Verify: `print_model_setting_local_over_project_over_user_under_the_variable_and_the_option` and `trusted_sources_run_in_order` stay green.
- [ ] AC5 The ledger row of R3 cites the new tests and no longer names this difference in its gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Scope

Owns: settings/user-switches.
Touches shared: the settings reader (one function), the hooks' loader.
Out of scope: managed settings (26), the `--settings` source (03) and what the keys switch off (F10, F08).

## Open questions

None.
