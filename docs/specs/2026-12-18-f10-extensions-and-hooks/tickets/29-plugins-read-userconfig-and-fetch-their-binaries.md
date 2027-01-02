---
id: f10-extensions-and-hooks/29
type: story
title: "A plugin's userConfig options are set and kept"
status: ready-for-agent
blocked_by: [33]
covers: [R51, R59]
areas: [plugins/config]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: A plugin's userConfig options are set and kept

## Outcome

A plugin's `userConfig` options are set by `plugin install --config` and `plugin configure`. Plain values are kept in `pluginConfigs` and sensitive ones in the protected credential store. Demo path: install a plugin with a `userConfig` option and read `pluginConfigs` in the user settings.

## Why

Ryuzi reads neither `userConfig` nor `plugin configure`. `plugin install --config` is refused until this ticket (ledger row R58). The removal forms leave the sensitive values out, because nothing stores them yet (ledger row R59). Spec: f10-extensions-and-hooks R51, R59.

The reference keeps sensitive values apart from the settings as `pluginSecrets` (chunk-fr35snwj.js). Ryuzi keeps them in the protected credential store under the plugin's id, as it keeps every other secret (ADR 0002, ADR 0050, ADR 0102).

## Interfaces

Consumes (exists at this ticket's base):
- `plugin install <plugin>` with its scopes and options, and the plugin manifest reader (existing).
- `plugin uninstall` and `plugin restore-set-aside`, which already treat the options of `pluginConfigs` (existing).
- The protected credential store, current-user DPAPI on Windows and the Keychain on macOS (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/extensions/plugin-userconfig-print.json` holds the `userConfig` refusals, `plugin install --config`, `plugin configure`, and secrets at uninstall and restore, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given a plugin with `userConfig` and `plugin install --config <key=value>` (repeatable), then each value is checked against the option's schema and a value that is not sensitive is stored in `pluginConfigs` of the user settings as recorded. A refused value does not stop the install: the plugin is installed, stdout says that `--config` was not applied, the exit status is 0, and no value of the command is saved (cases `install-refused`, `install-json`). Given a plugin that is installed already, then the new values are saved and the output says so, as the reference does from 2.1.353 on. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given a value of a sensitive option, by either command, then it is stored in the protected credential store under the plugin's id, and no settings file, log, output or Session record holds it. Given a value that the protector cannot protect, then the command reports the failure and saves nothing (cases `store-folder`, `store-readonly-configure`). Verify: a test at AS1 reads the profile after the run, and a test with a protector that fails.
- [ ] AC4 Given `plugin configure <plugin>`, then it lists the plugin's options with `required` or `optional` and `set` or `not set`. Given `--json`, then it prints the one JSON object the recording shows. Given `--values-stdin` and a JSON object of strings on stdin, then the values are saved and it prints `Configuration saved.` with the restart note, naming Ryuzi, or `No configuration changes.` when nothing changes (case `configure-stdin`). Given no piped input, a plugin that is not installed, or a refused value, then stderr and the exit status equal the recording. Verify: a test at AS1 per case, after the identity substitutions of ADR 0003 and ADR 0004.
- [ ] AC5 Given a plugin with stored sensitive values, when `plugin uninstall` runs, then they are deleted with its options, also with `--keep-data`. While another scope still holds the plugin, both stay (cases `uninstall-keep-data`, `uninstall-two-scopes`). Given values set aside, then `plugin restore-set-aside` gives them back and `--discard` deletes them. Given a store that cannot delete them, then the removal goes on and says which secrets may remain and what to do next, as the reference does since 2.1.346. Verify: a test at AS1 reads the store after each run, and one with a protector that refuses the deletion.
- [ ] AC6 The ledger row of R51 in `ledger.md` cites the new tests, the rows of R58 and R59 lose their waits for this ticket, the row of R51 keeps the use of the options until 68 is done, and `index.md` is regenerated with `make docs-index`. Verify: read the rows, then `make docs-check` prints no failure for the family folder.

## Edge cases to pin

- A manifest whose `userConfig` breaks the schema fails the install with exit 1. Each option needs `title` and `description` (case `manifest-refused`).
- A number and a boolean are stored as such, and every other value as text. A repeated key keeps the last value, and a `multiple` field keeps one text (cases `install-all`, `install-multiple`).
- `2.5` passes for a number, a missing folder passes for a `directory`, and a folder passes for a `file` (case `install-lenient`).
- Options are kept in the user settings at every install scope (case `install-scopes`).
- `plugin configure` needs the full id in its exact case. A disabled plugin can be configured (case `configure-targets`).
- `--values-stdin` refuses more than 256 KB, a value over 64 KB and a line break. An empty value changes nothing (cases `configure-stdin`, `configure-refused`).
- A save keeps the other members of `pluginConfigs`, also options that the manifest no longer names (case `settings-kept`).
- `restore-set-aside` keeps a current value over a set-aside one (cases `restore`, `restore-empty`).
- In its refusals, `plugin configure` replaces a sensitive value of the input by `…`, wherever its text occurs. `install --config` quotes it (case `redaction`). AC3 holds: Ryuzi puts no sensitive value into any output.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the settings files, the protected store, stdout, stderr and the exit status.

## Scope

Owns: plugins/config.
Touches shared: the `plugin install` argument parser and the protected credential store (a scope for a plugin).
Out of scope: The other install options and the install command itself (33, done). The use of the stored values in a plugin's hooks, skills and tool servers (68). A plugin's `binaries` (R53, withdrawn: the vendor's service holds the files). `--cowork` (R71, deferred). The recording uses only loopback addresses.

## Hints (may be stale)

- The reference's `userConfig` schema and `plugin configure` handler are in `chunk-w5hzhzjk.js` and `chunk-b5qwc574.js`.

## Open questions

None.
