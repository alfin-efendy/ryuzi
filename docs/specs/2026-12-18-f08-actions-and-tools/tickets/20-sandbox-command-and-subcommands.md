---
id: f08-actions-and-tools/20
type: story
title: "/sandbox and the sandbox subcommands act as recorded"
status: cancelled
blocked_by: [19]
covers: []
areas: [sandbox/commands]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: /sandbox and the sandbox subcommands act as recorded

## Outcome

Cancelled on 2027-01-01: the real sandbox waits until after the first release (product-parity/D52, D20 of `../spec.md`). Ticket 25 holds R47 and R48. What the commands answer while there is no sandbox is ticket 41. The number 20 stays with this file. The rest of this file is the text before the cancellation, for the spec that takes the sandbox up again, except for the open questions.

`/sandbox` shows the sandbox posture and changes it, and the `sandbox` subcommands (`install`, `status`, `uninstall`) install, report and remove the Windows sandbox user and network filters. Demo path: run `/sandbox` in the shell and each subcommand in a terminal, and compare the output with the recordings.

## Why

Ryuzi keeps `/sandbox` hidden and has no sandbox to show, and nothing records the subcommands. Spec: f08-actions-and-tools R47, R48.

## Interfaces

Consumes (exists at this ticket's base):
- `Bash and PowerShell commands run sandboxed under the sandbox settings` (from 19)
- The hidden built-in `/sandbox`, listed only for its exact name, and the hidden root subcommand `sandbox` (existing, ADR 0038).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/sandbox` and `sandbox` subcommands are recorded as fixtures, from the reference build 2.1.358, run only through the stock measuring harness (a terminal and print mode on loopback with a scripted mock Provider; its rules are in the `TASK-HEADER.md` of the stock probe folder, outside the repository). The recording holds these cases, each with the gate variable `CLAUDE_CODE_NANKEEN_KESTREL` unset and set: the `/sandbox` row typed in full and as a prefix, the screen after Enter, the argument hint, `sandbox status`, `sandbox install`, `sandbox uninstall` and `sandbox uninstall --json`, each with its output and exit status. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the gate variable unset and set (Ryuzi's name is `RYUZI_NANKEEN_KESTREL`, by ADR 0004) and the sandbox on and off, when `/sandbox` is typed and run in the shell, then the row, the posture it shows and the change it makes equal the recordings. Verify: a test at the shell seam compares the fixtures.
- [ ] AC3 Given `sandbox status`, `sandbox install` with the gate unset, and `sandbox uninstall` and `sandbox uninstall --json` on a PC where no sandbox account, group, stored password or network filter exists, then each output and exit status equal the recordings, with Ryuzi's product name in place of the reference's in the texts (ADR 0003). Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 Given a PC with no sandbox, when `sandbox install` runs past its gate and then `sandbox uninstall` runs, then `sandbox status` reports `installed` true after the first and false after the second, and the account, the group, the stored password and the network filters that the `uninstall` text names exist after the first and are gone after the second. Verify: manual: one run on a PC the owner agrees to change, which the pull request describes.
- [ ] AC5 The ledger rows of R47, R48 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs and terminal runs against the mock Provider, observed through the output, the exit status and the cell grid, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out. The effects of AC4 cannot be observed in an isolated profile, because the account, the group and the network filters belong to the whole PC.

Guards that hold at the base and must keep holding: with the gate unset, `/sandbox` is listed only for its exact name (row `◯ sandbox disabled (⏎ to configure)`, `apps/cli/tests/terminal_discovery.rs::hidden_hosted_and_color_commands`, ADR 0038), and root help does not list `sandbox`.

## Edge cases to pin

- `sandbox accept-program [path]`, a hidden subcommand, lets the reference run a moved or newly installed program (`chunk-sk23fbq3.js`). The recording shows its output without a path, with a path that is no program, and with the gate unset.
- `/sandbox exclude` also takes a command when `--settings` turns the sandbox on. 2.1.352 mended a refusal there.
- `sandbox uninstall` on a PC that is not Windows answers `unavailable` and exits 1.
- `sandbox install` and `sandbox uninstall` exit 0 only for the statuses the recording shows as success (`ok`, and for `uninstall` also `not_installed`).

## Scope

Owns: sandbox/commands, including the reading of the gate variable `RYUZI_NANKEEN_KESTREL` for `/sandbox` and the subcommands.
Touches shared: the command registry (one entry).
Out of scope: running commands sandboxed (19), and `edit-sandbox-settings` (25).

## Hints (may be stale)

The reference's `sandbox` subcommands are in `chunk-sk23fbq3.js` (`s.command("sandbox",{hidden:!0})`), their handlers in `chunk-hybd1cvr.js` (`sandboxInstallHandler`, `sandboxStatusHandler`, `sandboxUninstallHandler`), the gate `WQ()` in `chunk-1p5983y6.js` (Windows only; on when `CLAUDE_CODE_NANKEEN_KESTREL` is set, otherwise a vendor flag that is off), and the `/sandbox` descriptor in `chunk-apeq4vjx.js`. The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files. The `status` line carries `statusVersion` 3. A `sandbox install` that is past its gate asks Windows for administrator approval, so the harness cannot record it.

## Open questions

None. The owner decided on 2027-01-01 that real confinement waits until after the first release. What was asked here (the computer of the recording and the name of the Windows account) is in the list of ticket 25 for the spec that takes it up.
