---
id: f08-actions-and-tools/15
type: story
title: "Bypass variables, --inherit-permission-mode and --permission-prompt-tool act as recorded"
status: ready-for-agent
blocked_by: []
covers: [R30, R33, R34]
areas: [permission/modes]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: Bypass variables, --inherit-permission-mode and --permission-prompt-tool act as recorded

## Outcome

`--inherit-permission-mode`, `--permission-prompt-tool` and `--permission-prompts` change the Session's mode and the answers to permission prompts as the reference does. Demo path: start print runs with each option and compare the mode, the decisions and the results with the recordings.

## Why

Ryuzi only parses these three options, and nothing records their effect. Spec: f08-actions-and-tools R30, R33, R34. The bypass options and settings of R30 are built and recorded (ADR 0025, "Bypass permissions in the interactive shell"); what is left of R30 are the two bypass variables, which this ticket does not build (see Scope).

## Interfaces

Consumes (exists at this ticket's base):
- The permission modes and their start-up precedence, and `permissions.defaultMode` (existing).
- Tool servers started from `--mcp-config`, and their tools named `mcp__<server>__<tool>` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `--inherit-permission-mode`, `--permission-prompt-tool` and `--permission-prompts` are recorded as fixtures, with the harness of `stock/TASK-HEADER.md`. The cases are (a) `--inherit-permission-mode` with each of `default`, `acceptEdits`, `plan`, `dontAsk`, `bypassPermissions`, `auto` and a value outside the choices, alone, with `--permission-mode`, with `permissions.defaultMode` in the user settings, and with `--dangerously-skip-permissions`, each observed in the `permissionMode` of the first record of `--output-format stream-json --verbose` and in the decision of one Bash call; (b) `--permission-prompt-tool` naming a tool of a stub tool server that allows, denies, allows with a changed input, and fails, a name no tool has, and the option without `-p`; (c) `--permission-prompts` with `host`, `none` and a value outside the choices, for a call that would prompt. A case that starts the stub server is written and, if the harness's command sandbox cannot start it, listed under the heading "To be run outside the sandbox" that `stock/TASK-HEADER.md` asks for. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each case of (a), then the Session's mode and the Bash call's decision equal the recording. `auto` and a value outside the choices are handled as the recording shows, and a mode that Ryuzi does not offer (ADR 0025) is refused as `--permission-mode auto` is. Verify: a test at the print seam compares the fixtures.
- [ ] AC3 Given each case of (b), then a call that would prompt is answered by the named tool as recorded: allowed, denied with the tool's message, allowed with the changed input, or refused when the tool fails or does not exist, and the option without `-p` ends as recorded. Verify: a test at the print seam compares the fixtures, with a stub tool server in the test.
- [ ] AC4 Given each case of (c), then a call that would prompt is denied automatically with `none` and is decided as without the option with `host`, and a value outside the choices is refused as recorded. Verify: a test at the print seam compares the fixtures.
- [ ] AC5 The ledger rows of R33 and R34 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, and the row of R30 has the state `partial` with the two bypass variables named in its gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk. A recording sets the reference's variable names; a Ryuzi test sets the `RYUZI_...` name (ADR 0004).

## Edge cases to pin

- The reference uses `--inherit-permission-mode` only when `--permission-mode`, `--dangerously-skip-permissions` and the settings' mode give none. The recording of (a) decides each combination.

## Scope

Owns: permission/modes.
Touches shared: the root option parser (three options, already parsed).
Out of scope: the permission rules and added directories (F09), and the control request that carries a permission prompt to an SDK host (F11). Also out of scope are the two bypass variables of R30, for these reasons.
- `CLAUDE_CODE_EVEN_MORE_DANGEROUSLY_SKIP_PERMISSIONS` lifts the reference's check of dangerous `rm` commands in bypass mode, but only when managed settings and the plugin hooks were read and no deny rule, ask rule or `PermissionRequest` hook exists. ADR 0025's amendment of 2026-12-17 refuses a recursive forced removal of the project root in every permission mode, and the harness cannot record managed settings (ADR 0078). Ryuzi keeps ADR 0025: the variable lifts nothing.
- `CLAUDE_CODE_RELAUNCH_BYPASS_SWITCH` is a handshake between a process and its relaunched child (`held:<pid>:<start token>`), read once and unset. No user or script sets it, and Ryuzi has no auto-mode relaunch (spec D7).

## Hints (may be stale)

The reference reads the inherited mode in `chunk-6cmfpxzf.js` and `chunk-7n4mfxe1.js` (`Kbo`), and the options in `chunk-ht86dyvc.js`. The bypass variables are in `chunk-jr8btpsj.js` (`cjd`, `Dor`, `U_i`) and `chunk-8wnzpmd9.js`.

## Open questions

None.
