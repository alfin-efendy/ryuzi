---
id: f02-terminal-interaction/30
type: story
title: "The status line runs its command and draws its output"
status: ready-for-agent
blocked_by: [11]
covers: [R27]
areas: [statusline/command]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: The status line runs its command and draws its output

## Outcome

The `statusLine` command runs with the Session's JSON on stdin and its output is drawn below the composer, with its padding, its refresh interval and the option to hide the Vim mode indicator. Demo path: Set `statusLine` to `{"type":"command","command":"<a command that prints one line>"}` in the settings file and see its output below the composer at 120x40.

## Why

R27 is unmeasured: nothing records a configured status line, and Ryuzi runs none. Spec: f02-terminal-interaction R27.

## Interfaces

Consumes (exists at this ticket's base):
- The current `vim.mode`, independent of the drawn indicator (from 11)
- The Provider usage windows available to `/usage` (existing `AccountUsage` in `plan/usage.rs`).
- The command runner that the hooks use, in `crates/ryuzi-engine/src/adapters/output/hooks.rs` (existing)
- The settings reader of `crates/ryuzi-engine/src/adapters/output/settings.rs`, which knows `statusLine` by name only (existing)
Produces (exact, because 31 builds on it):
- The `statusLine` setting read as `{"type":"command","command":<string>,"padding":<number>,"refreshInterval":<number of at least 1>,"hideVimModeIndicator":<boolean>}`, where the last three members are optional, and the JSON that the command receives on stdin, as the AC2 test pins it.

## Acceptance criteria

- [ ] AC1 Record `status-line-120x40.json` through the stock harness. Log stdin, working directory, refresh times and environment names only. Print one line, two lines and coloured text. Compare padding absent, 0 and 4. Use a counter at `refreshInterval` 1. Exercise each Vim mode with `hideVimModeIndicator` absent, true and false. Include `disableAllHooks`, a Turn, permission and Model changes and cancellation of a slow run. In `coverage` map each stdin member to a recorded case or source branch and name each deliberate omission (D16). Verify: inspect the fixture, command files and input steps for build 2.1.337.
- [ ] AC2 Send every recorded stdin member for which Ryuzi has data. Match the names, nesting, types and conditional presence in AC1. Use the recorded directory and map environment names under ADR 0004. Match padding, truncation, colour, refresh and cancellation. Verify: compare AS2 frames, timestamps and captured stdin member by member.
- [ ] AC3 Send `vim.mode` while Vim is enabled, including when `hideVimModeIndicator` hides the footer indicator. When false or absent, keep the indicator rules of 11. Verify: compare AC1 stdin and AS2 rows across mode changes and with Vim off.
- [ ] AC4 Given a workspace whose trust was not accepted, or `disableAllHooks` true as the AC1 fixture records it, then the command does not run. Verify: a test at AS4 observes that the command's marker file is not written. The untrusted case follows the reference's source (chunk-7efwbsvy.js: "Status line command skipped: workspace trust not accepted"), because the harness trusts its workspace.
- [ ] AC5 When the Provider account in use reports usage windows, send `rate_limits.five_hour` and `rate_limits.seven_day` independently as available, each with `used_percentage` and `resets_at` in the units of chunk-7efwbsvy.js `gBo`. Include `spend_limit` only for corresponding real overage data. Omit an empty block. Verify: feed the `/usage` data for neither, each and both windows to a command that captures stdin. Compare nested values and missing keys.
- [ ] AC6 The ledger row of R27 in `ledger.md` names the new tests and retains the D16 omissions by member name in its gap, `make docs-index` was run and `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Edge cases to pin

- `padding` is a number, `refreshInterval` a number of at least 1 (an invalid value is ignored), and `hideVimModeIndicator` a boolean (chunk-w5hzhzjk.js). The refresh interval is in seconds, and the command also re-runs on events: a change of the permission mode, the Vim mode, the Model, the token usage and a new assistant message, debounced (chunk-7efwbsvy.js, class `ioe`).
- A new run aborts the run still going.
- Under D16 the hosted omissions are `remote` (including `remote.session_id`) and `workspace.cloud_dir`. Do not manufacture hosted spend data. `rate_limits.spend_limit` and its `used_percentage`, `resets_at`, `used_usd`, `limit_usd` and `period` are absent where the Provider supplies no counterparts. Keep real local and Provider data, including `cost` and `prompt_cache` when applicable (`wBo`). List any further missing data by exact path here, in `coverage` and in the R27 gap after recording. The fixture wins over this inventory.
- The reference puts these members in the stdin JSON, each when it applies (chunk-7efwbsvy.js, `gBo`): the base members of a hook input (chunk-apeq4vjx.js, `ly`: `session_id`, `transcript_path`, `cwd`, `scratchpad_dir`, `prompt_id`, `permission_mode`, `agent_id`, `agent_type`), `session_name`, `model` (`id`, `display_name`), `workspace` (`current_dir`, `project_dir`, `added_dirs`, `git_worktree`, `repo`), `version`, `output_style` (`name`), `cost`, `context_window`, `exceeds_200k_tokens`, `fast_mode`, `effort`, `thinking`, `rate_limits`, `vim` (`mode`), `agent` (`name`), `remote`, `pr`, `worktree` and `prompt_cache`. The AC1 fixture decides which of them the harness's run shows.
- `version` holds Ryuzi's own version, not the reference's (ADR 0003).
- Ryuzi reads the setting from `~/.ryuzi/settings.json` and `.ryuzi/settings.json` (ADR 0004, ADR 0005).

## Scope

Owns: statusline/command.
Touches shared: the rows below the composer (with 32, the footer), and the Vim mode indicator of ticket 11.
Out of scope: /statusline (51) and the agent panel (31), the rows of other tickets of this set, and 80x24 comparisons that have no recording at that size.

## Hints (may be stale)

- The probe harness: `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` states its rules. A status-line command starts a shell, which the harness's sandbox cannot run: the case is written and checked up to the shell, and then run outside the sandbox, as the section "Cases in which the comparator itself starts a shell" of that file says. The harness launches the reference at 120x40.
- A command that reads its stdin and writes it to a file, such as a short script run through the shell the reference uses, gives the recording the JSON.

## Open questions

None.
