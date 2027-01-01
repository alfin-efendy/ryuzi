---
id: f03-command-and-mention-discovery/13
type: story
title: "The fileSuggestion setting replaces the built-in file index"
status: ready-for-agent
blocked_by: [10]
covers: [R27]
areas: [discovery/file-suggestion]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: The fileSuggestion setting replaces the built-in file index

## Outcome

The `fileSuggestion` setting replaces the built-in file index with a command's output for @ suggestions. A project's command does not run in a folder nobody trusted. Demo path: set the key to a script that prints two paths, type `@` and see both.

## Why

Row R27 is unmeasured: nothing records the command, and Ryuzi only knows the key's name. Spec: f03-command-and-mention-discovery R27.

## Interfaces

Consumes (exists at this ticket's base):
- The @ file index, with its ignore rules, as the one source of file rows (from 10).
- The command hook runner and the JSON input that a hook command receives (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a `fileSuggestion` command is recorded in new fixtures under `tests/fixtures/discovery/`, for each case: a command that prints paths, a command that prints nothing, a command that exits non-zero, a command that runs past 5 seconds, `disableAllHooks: true`, and the query as the command receives it. The reference starts a shell for the command, which the probe harness cannot do inside its sandbox, so the cases are marked `To be run outside the sandbox` and run by whoever owns the harness. Verify: manual: the fixtures exist, each records its `conditions` as the existing discovery fixtures do, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `fileSuggestion` set to `{"type": "command", "command": "<script>"}` and a command that prints paths, when `@` lists suggestions in a trusted folder, then the rows equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given a `fileSuggestion` command in a project's settings and a folder nobody trusted, then the command does not run, neither for a prompt in print mode nor for the control request `file_suggestions` once f11-peer-and-control-protocols/41 has built it (ADR 0006, ADR 0052). Verify: a test at the executable seam whose command writes a file, and the file does not exist after the run.
- [ ] AC4 Given a command that fails, prints nothing or runs past 5 seconds, and given `disableAllHooks: true`, then the list behaves as recorded. Verify: a test at the terminal seam compares the fixtures.
- [ ] AC5 The ledger row of R27 has the state `partial` with the new tests as proof, and its one gap is the debug line for a run with the trust flag, which is deferred with f09-settings-and-policy/R40 (server and web-app phase). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent. AC3 is observed at AS1, the executable with pipes and a fresh profile.

## Edge cases to pin

The reference's source settles these, and the recording of AC1 confirms them. Where a recording differs from this list, the recording wins.
- The command runs through the hook runner, with the hook JSON input plus the field `query`. It has 5 seconds.
- The output is split at line ends, each line trimmed, empty lines dropped, and the list is capped at the list's row limit. A non-zero exit, an abort or a timeout gives no rows, and the built-in index is not used then.
- The command replaces the built-in index for every query, the bare `@` included. With `disableAllHooks: true` the built-in index is used.

## Scope

Owns: discovery/file-suggestion.
Touches shared: the settings reader (one key, `fileSuggestion`).
Out of scope: the settings sources and trust (F09), the built-in index (10), the control request `file_suggestions` itself (f11-peer-and-control-protocols/41), and the debug line `Skipping the fileSuggestion command: nobody vouched for this folder. Using the built-in file index.`. The reference writes that line only in a non-interactive run with its trust flag set (`--ignore-persisted-trust` or its variable). Ryuzi has that flag only from the server and web-app phase (f09-settings-and-policy/R40), and the line comes with it.

## Hints (may be stale)

The reference declares the key in `chunk-w5hzhzjk.js`. The skip line is in `chunk-apeq4vjx.js`, in the function that reads the setting, which sits beside the function that runs the command and the line `Skipping FileSuggestion command execution - workspace trust not accepted`. The listing that calls them is `cgc` in `chunk-bvx2hrjb.js`.

## Open questions

None.
