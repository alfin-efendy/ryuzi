---
id: f10-extensions-and-hooks/29
type: story
title: "Plugins read userConfig and fetch their binaries"
status: draft               # waits for the two open questions below
blocked_by: [33]
covers: [R51, R53]
areas: [plugins/config-and-binaries]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: Plugins read userConfig and fetch their binaries

## Outcome

A plugin's `userConfig` options are set by `plugin install --config` and `plugin configure` and kept in `pluginConfigs`, and its `binaries` are fetched into its `bin` folder at install, pinned by SHA-256. Demo path: install a plugin with a `userConfig` option and read `pluginConfigs` in the user settings.

## Why

Nothing records `userConfig`, `plugin configure` or `binaries`, and Ryuzi reads and fetches none. Spec: f10-extensions-and-hooks R51, R53.

## Interfaces

Consumes (exists at this ticket's base):
- `plugin install <plugin>` with the scope and the options that 33 accepts, and the plugin manifest reader (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `userConfig` (each option `type` of `string`, `number`, `boolean`, `directory` and `file`, and `required`, `default`, `multiple`, `min`, `max`, `options` and `sensitive`), for `plugin install --config <key=value>` and for `plugin configure` (with `--json` and `--values-stdin`) is recorded as a fixture beside the existing ones. The recording follows the probe harness: print mode with piped stdin, a fresh profile and workspace, every address on loopback, no file of the user's home read. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a plugin with `userConfig` and `plugin install --config <key=value>` (repeatable), then each value is checked against the option's schema and a non-sensitive value is stored in `pluginConfigs` of the user settings as recorded. A refused value stops the install as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `plugin configure <plugin>`, then it lists the plugin's options with `required` or `optional` and `set` or `not set`. Given `--json`, then it prints the one JSON object the recording shows. Given `--values-stdin` and a JSON object of strings on stdin, then the values are saved and it prints `Configuration saved.` with the restart note, naming Ryuzi. Given no piped input, a plugin that is not installed, or a refused value, then stderr and the exit status equal the recording. Verify: a test at AS1 per case, after the identity substitutions of ADR 0003 and ADR 0004.
- [ ] AC4 The reference's behaviour for `binaries` is recorded as a fixture beside the existing ones, by the probe harness's rules. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC5 Given a plugin with `binaries`, when it is installed, then each is fetched into `bin` and checked against its SHA-256, and a mismatch refuses the install. Verify: a test at AS1 against a loopback server.
- [ ] AC6 The ledger rows of R51 and R53 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, and `index.md` is regenerated with `make docs-index`. Verify: read the rows, then `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the settings files, stdout, stderr and the exit status, and a loopback server for AC5.

## Scope

Owns: plugins/config-and-binaries.
Touches shared: the `plugin install` argument parser, which 33 extends first.
Out of scope: The other install options and the install command itself (33). The use of the stored values in a plugin's hooks and tool servers. `--cowork` (R71, deferred). The recording uses only loopback addresses.

## Hints (may be stale)

- The reference's `userConfig` schema and `plugin configure` handler are in `chunk-w5hzhzjk.js` and `chunk-b5qwc574.js`; its fetch of `binaries` is in `chunk-apeq4vjx.js`.

## Open questions

- Where the binaries come from: the reference fetches a binary from the vendor's own service, with the account's sign-in, and only when `CLAUDE_CODE_PLUGIN_BINARY_ASSETS` or a vendor flag is on. AC4 and AC5 cannot be built until the owner decides what R53 is. See the questions returned with this ticket.
- Where the secrets of a `sensitive` option are kept: AC2 to AC3 store only non-sensitive values until that is decided.
