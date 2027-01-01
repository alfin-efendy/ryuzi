---
id: f08-actions-and-tools/15
type: story
title: "The mode and prompt options, and the setting that denies in place of asking, act as recorded"
status: ready-for-agent
blocked_by: []
covers: [R29, R30, R33, R34]
areas: [permission/modes]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: The mode and prompt options, and the setting that denies in place of asking, act as recorded

## Outcome

`--inherit-permission-mode`, `--permission-prompt-tool` and `--permission-prompts` change the Session's mode and the answers to permission prompts as the reference does, and `permissions.denyInsteadOfPrompting` denies every call that would ask, in every kind of Session. Demo path: start print runs with each option and compare the mode, the decisions and the results with the recordings.

## Why

Ryuzi takes `--inherit-permission-mode` for a Session that the agents view starts, and only parses the other two. Nothing records the effect of any of them. Ryuzi does not read `permissions.denyInsteadOfPrompting` at all: the name stands only in the key order of `crates/ryuzi-engine/src/adapters/output/settings.rs`, so a Session with the setting still asks. By the source it does "what --permission-prompts none does for -p, in every kind of session, subagents and agent teams included". Allow rules, the mode and PermissionRequest hooks decide first, the Model is told and the Turn goes on, and its questions and plan mode's tools are not offered (`chunk-w5hzhzjk.js`). Spec: f08-actions-and-tools R29, R30, R33, R34. The bypass options and settings of R30 are built and recorded (ADR 0025, "Bypass permissions in the interactive shell"); what is left of R30 are the two bypass variables, which this ticket does not build (see Scope).

## Interfaces

Consumes (exists at this ticket's base):
- The permission modes and their start-up precedence, and `permissions.defaultMode` (existing).
- Tool servers started from `--mcp-config`, and their tools named `mcp__<server>__<tool>` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `--inherit-permission-mode`, `--permission-prompt-tool` and `--permission-prompts` are recorded as fixtures, with the harness of `stock/TASK-HEADER.md`. The cases are (a) `--inherit-permission-mode` with each of `default`, `acceptEdits`, `plan`, `dontAsk`, `bypassPermissions`, `auto` and a value outside the choices, alone, with `--permission-mode`, with `permissions.defaultMode` in the user settings, and with `--dangerously-skip-permissions`, each observed in the `permissionMode` of the first record of `--output-format stream-json --verbose` and in the decision of one Bash call; (b) `--permission-prompt-tool` naming a tool of a stub tool server that allows, denies, allows with a changed input, and fails, a name no tool has, and the option without `-p`; (c) `--permission-prompts` with `host`, `none` and a value outside the choices, for a call that would prompt; (d) `permissions.denyInsteadOfPrompting` true in the user, project and local file, in the shell and in print mode, with a Bash call, a Write and a sub-agent's call that would ask, with an allow rule, with a PermissionRequest hook that allows, and beside `--permission-prompt-tool`, each with the tools that the request offers. A case that starts the stub server is written and, if the harness's command sandbox cannot start it, listed under the heading "To be run outside the sandbox" that `stock/TASK-HEADER.md` asks for. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each case of (a), then the Session's mode and the Bash call's decision equal the recording. `auto` and a value outside the choices are handled as the recording shows, and a mode that Ryuzi does not offer (ADR 0025) is refused as `--permission-mode auto` is. Verify: a test at the print seam compares the fixtures.
- [ ] AC3 Given each case of (b), then a call that would prompt is answered by the named tool as recorded: allowed, denied with the tool's message, allowed with the changed input, or refused when the tool fails or does not exist, and the option without `-p` ends as recorded. Verify: a test at the print seam compares the fixtures, with a stub tool server in the test.
- [ ] AC4 Given each case of (c), then a call that would prompt is denied automatically with `none` and is decided as without the option with `host`, and a value outside the choices is refused as recorded. Verify: a test at the print seam compares the fixtures.
- [ ] AC5 Given each case of (d), then the call that would ask is denied at once with the recorded text, no prompt is drawn, the Turn goes on, and the tools that the recording leaves out are not offered. A call that a rule, the mode or the hook allows runs. Verify: a test at each seam compares the fixtures.
- [ ] AC6 The ledger rows of R33 and R34 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, the row of R29 cites the new tests and no longer names this setting in its gap, and the row of R30 has the state `partial` with the two bypass variables named in its gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk. The shell at AS2 for case (d). A recording sets the reference's variable names; a Ryuzi test sets the `RYUZI_...` name (ADR 0004).

## Edge cases to pin

- The reference uses `--inherit-permission-mode` only when `--permission-mode`, `--dangerously-skip-permissions` and the settings' mode give none. The recording of (a) decides each combination.

## Scope

Owns: permission/modes.
Touches shared: the root option parser (three options, already parsed) and the settings reader (one key).
Out of scope: the permission rules and added directories (F09), and the control request that carries a permission prompt to an SDK host (F11). Also out of scope are the two bypass variables of R30, for these reasons.
- `CLAUDE_CODE_EVEN_MORE_DANGEROUSLY_SKIP_PERMISSIONS` lifts the reference's check of dangerous `rm` commands in bypass mode, but only when managed settings and the plugin hooks were read and no deny rule, ask rule or `PermissionRequest` hook exists. ADR 0025's amendment of 2026-12-17 refuses a recursive forced removal of the project root in every permission mode, and the harness cannot record managed settings (ADR 0078). Ryuzi keeps ADR 0025: the variable lifts nothing.
- `CLAUDE_CODE_RELAUNCH_BYPASS_SWITCH` is a handshake between a process and its relaunched child (`held:<pid>:<start token>`), read once and unset. No user or script sets it, and Ryuzi has no auto-mode relaunch (spec D7).

## Hints (may be stale)

The reference reads the inherited mode in `chunk-6cmfpxzf.js` and `chunk-7n4mfxe1.js` (`Kbo`), and the options in `chunk-ht86dyvc.js`. The bypass variables are in `chunk-jr8btpsj.js` (`cjd`, `Dor`, `U_i`) and `chunk-8wnzpmd9.js`.

## Open questions

None.
