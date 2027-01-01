---
id: f08-actions-and-tools/41
type: story
title: "The sandbox commands, tool input and settings answer that there is no sandbox"
status: ready-for-agent
blocked_by: [38]
covers: [R46]
areas: [sandbox/unavailable]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: The sandbox commands, tool input and settings answer that there is no sandbox

## Outcome

`/sandbox` says that Ryuzi has no sandbox, `ryuzi sandbox status` and `sandbox install` answer a script with the reference's JSON, a call with `dangerouslyDisableSandbox` runs as any other, and every key of the `sandbox` settings is checked and kept. Demo path: run `ryuzi sandbox status` and read `"available":false`.

## Why

The real sandbox waits until after the first release (product-parity/D52). On Windows the reference answers these questions without one too, because its own sandbox is behind a switch that is off for every ordinary user. Ryuzi answers none of them. Spec: f08-actions-and-tools R46.

- `/sandbox`: the reference draws `Sandboxing only works on macOS, Linux, and WSL2.` (`tests/fixtures/discovery/argument-rows-and-hidden-commands-120x40.json`, launch 8; the same with an argument in `tests/fixtures/discovery/slash-args-row-120x40.json`). In Ryuzi, Enter on it runs nothing.
- The hidden subcommands (`chunk-hybd1cvr.js`): `sandbox install` prints `{"status":"unavailable","message":"The Windows sandbox is not enabled on this build."}` and exits 1, `sandbox status` prints one JSON line with `"available":false` and exits 0, and `sandbox uninstall` says that nothing is installed and exits 0. Ryuzi ends all three with `ryuzi: unsupported invocation`.
- Bash's input: every recorded offer holds `dangerouslyDisableSandbox`, a boolean, as its last key (`tests/fixtures/background/subagent-offer-print.json`). Ryuzi's schema leaves it out, and `apps/cli/tests/print/switches.rs::the_disable_switch_takes_run_in_background_out_of_bash_and_agent` makes an exception for it. By the source a call with it asks nothing extra while no sandbox is on (`chunk-apeq4vjx.js`, `_or`), and its result carries the key.
- The keys: Ryuzi knows `sandbox` by name only, so a wrong type in it is not found, where the reference skips the file (`chunk-w5hzhzjk.js`, `hwn`).

## Interfaces

Consumes (exists at this ticket's base):
- `the reason why no sandbox is there, as one text, and the check whether the settings in effect require one` (from 38)
- The hidden built-in `/sandbox`, which is listed only for its exact name, and the command word `sandbox` of the command line (existing, ADR 0038).
- The reader that skips a settings file with a refused value (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/settings/sandbox-unavailable-print.json and its form at 120x40, with `CLAUDE_CODE_NANKEEN_KESTREL` unset. (a) `sandbox status` with no `sandbox` settings, with `enabled` true, and with `enabled` true beside `allowUnsandboxedCommands` false; `sandbox install`; `sandbox` alone; `sandbox uninstall` with and without `--json`. (b) `/sandbox`, `/sandbox install`, `/sandbox uninstall` and `/sandbox exclude "npm run test:*"` in the shell, and `-p "/sandbox"`. (c) A Bash call with `dangerouslyDisableSandbox` true and one with false, in the default mode with and without an allow rule and in bypassPermissions, with a PreToolUse hook that logs its input. (d) A user file whose `sandbox` object holds one valid key of each group, one with an unknown key in it, and one each with a wrong type at `sandbox.enabled`, `sandbox.excludedCommands` and `sandbox.network.allowedDomains`. Each case records the output, the exit status, the records, the requests and the files left. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given `/sandbox`, alone or with any argument, then its one result row is `/sandbox is not available in Ryuzi.`, no file changes and no request is sent. The recorded sentence names platforms on which Ryuzi has no sandbox either. The menu row and its rule stay as they are. Verify: a test at the shell seam, and `apps/cli/tests/terminal_discovery.rs::hidden_hosted_and_color_commands` stays green.
- [ ] AC3 Given `ryuzi sandbox status`, then stdout is one JSON line with the members and types of the recording, and the exit status is 0. `available`, `installed`, `supported` and `enabled` are false, and `unavailableReason` holds the text of 38 where the recording holds one. Given `ryuzi sandbox install`, then the line and the exit status 1 equal the recording. Given `sandbox` alone, then the answer equals the recording with Ryuzi's name. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 Given `ryuzi sandbox uninstall`, then it prints `The Windows sandbox isn't installed on this PC, so nothing was removed.` and exits 0, and with `--json` it prints one line with the recorded members, `status` `not_installed`, an empty `leftBehind` and `filtersChecked` false. The recorded sentence about an account named `ClaudeCodeSandbox` is left out, because Ryuzi creates no account. Nothing on the computer is read or changed. Verify: a test at the executable seam.
- [ ] AC5 Given any request that offers Bash, then its schema holds `dangerouslyDisableSandbox` as a boolean in its recorded place, and the exception in `the_disable_switch_takes_run_in_background_out_of_bash_and_agent` is gone. Given a call with it, true or false, then the decision, the question and the run are those of the same call without it, and the record, the hook's input and the tool's result object hold the key as recorded. Verify: a test at the print seam compares the fixture.
- [ ] AC6 Given a settings file whose `sandbox` object is valid, then the file loads, a Ryuzi command that writes the file keeps every key, and no key but `enabled` and `failIfUnavailable` changes what a run does. Given a wrong type in it, then nothing of the file applies, as recorded, and the notice of f09-settings-and-policy/07 names the key's path. Verify: a unit test of the settings reader for each `sandbox` row of `research/surface.md`, and a test at the print seam compares the fixture.
- [ ] AC7 The ledger row of R46 cites the new tests, and its gap names only what 38 and 42 still hold. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs and the executable's commands, observed through their output, the exit status, the request bodies and the files left, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out.

## Edge cases to pin

- `sandbox uninstall` of the reference removes a real account where there is one. Before its case is recorded, `net user ClaudeCodeSandbox` must find none. Otherwise the case is left out, and the texts of AC4 stand on the source.
- The PowerShell tool gets the same input with ticket 11, whose schema is compared with its own recording.
- `-p "/sandbox"` answers as f01-cli-and-print/28 has it for a command that cannot run there.
- `ryuzi sandbox` stays out of root help.

## Scope

Owns: sandbox/unavailable.
Touches shared: the command registry (one entry), the command line's parser (one word), Bash's schema and the settings reader.
Out of scope: confining a command, and every effect of a key that needs a sandbox (25); `accept-program` (25, by the source it has nothing to do on Windows); managed settings (42).

## Open questions

None.
