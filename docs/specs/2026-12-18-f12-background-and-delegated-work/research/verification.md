# Verification: F12 background and delegated work

The second agent's check of the draft (R10 of the docs-restructure-parity-audit spec), on 2026-12-18. The agent started with a fresh context and read this folder, the reference (the `modules/` folder of the reference build 2.1.337, searched, never run) and the code of the repository. It merged the integration tip first, which holds the amended root spec (product-parity/D45, D46), and applied the run's ownership rules of 2026-12-18 and the owners of the 45 items listed by two families.

## Method

- Every reference evidence quote of `spec.md` and `research/surface.md` was searched as fixed text in the chunk it names: 77 quotes in `spec.md` and 292 in the surface list after the fixes, none missing.
- Every proof of `ledger.md` was looked up: each `<file>.rs::<function>` as a `fn` in that file, and each fixture path as a file of `tests/fixtures/`. All exist. For the rows marked `delivered` or `partial`, the test bodies were read to see whether they compare the fixture or the behaviour the row names.
- The name constant of each F12 tool was resolved through the chunks' imports (for example `Vb="EnterWorktree"` in `chunk-k45ex6ez.js`, `Na="ScheduleWakeup"` and `SC="CronDelete"` in `chunk-ejxvn9mc.js`, `pa="TaskStop"` and `NUn=["KillShell","KillBash"]` in `chunk-8nkxfv5j.js`), and the `isEnabled` gate of each tool definition was read where the definition has one.
- The surface list was compared with the surface lists of every other family: F01 to F09 on the integration tip, F10, F11, F13, F14 and F15 on their draft branches, read with `git show`.
- An env-var search with the subjects of spec D11 (`AGENT`, `BG_`, `BACKGROUND`, `DAEMON`, `WORKTREE`, `TEAM`, `TMUX`, `WORKFLOW`, `CRON`, `LOOP`, `PROACTIV`, `POLL`, `MCP_TASK`, `TASK`, `SPAWN`, `COORDINATOR`, `FORK`, `JOB`) over the registry of `chunk-gw03y702.js` and the `process.env` names gave 159 names; the 17 that no family lists were read one by one.

## Rows checked

31 requirement rows, the ledger rows the first implementer left most open (R1's gap, the `delivered` rows and the boundary rows), and the two tools the tool search misses.

| Row | Checked against | Result |
|---|---|---|
| R1 | `apps/cli/tests/tool_loop/agent.rs::offer` and `tests/fixtures/background/subagent-offer-print.json`: the fixture's Agent offer has 7 properties (`description`, `prompt`, `subagent_type`, `model`, `effort`, `run_in_background`, `isolation`), Ryuzi's 4; the test compares only the property types | mismatch 1 |
| R2 | `apps/cli/tests/tool_loop/agent.rs::run_2` replays case 1 of `subagent-run-print.json`; `chunk-7pst6nva.js`: "Subagent hand-back enforcement failed" | matches |
| R3 | `subagent-run-print.json`: `Async agent launched successfully.` and `started_in_background` 1; `apps/cli/tests/tool_loop/agent.rs::background` asserts Ryuzi's refusal | matches |
| R6 | `chunk-gw03y702.js`: `CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH:()=>WN`; `chunk-2nx44caz.js`: `spawnDepth` | matches |
| R10 | `chunk-apeq4vjx.js`: `agentType:"general-purpose"`, `"Explore"`, `"Plan"`, `"statusline-setup"`, `YSa="claude-code-guide"`, and `if(r.CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS&&pe())return"none"`, where `pe()` is `!…isInteractive()` (`chunk-1fxgzmkf.js`) | mismatch 2 |
| R13 | `apps/cli/tests/tool_loop/agent.rs::custom_type` and the tests that read `subagent-custom-print.json` | matches |
| R16 | `apps/cli/tests/tool_loop/agent.rs::bash_denied` and `bash_allowed` read `subagent-bash-120x40.json`; the interactive prompt is the stated gap | matches |
| R17 | `SubagentHandback` (`Qc="SubagentHandback"`, `chunk-0v69peg1.js`) is defined in `chunk-dy1shxyf.js` and again in `chunk-r8434nwf.js` | matches |
| R18 | `chunk-p24nzdnr.js`: `name:"list-agents",aliases:["peers"]`; ListAgents' gate `Bu().messagingBeyondOwnAgentsDisabled||Yl()` | matches |
| R20 | `chunk-9183rhzk.js`: SendFile's gate `function fKt(){return Yl()&&S("tengu_send_file",!1)}`, a feature flag that defaults off | mismatch 3 |
| R23 | `chunk-apeq4vjx.js`: `Zon=20`, the default of `CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS` | matches |
| R25 | `chunk-apeq4vjx.js`: `name:"subtask",description:"Send a subagent off with your full context; its result comes back here"` | matches |
| R26 | `chunk-apeq4vjx.js`: `/agents` "(removed) …"; `crates/ryuzi-engine/src/domain/command.rs` lists `agents` with Ryuzi's own removal text | matches; boundary item |
| R27 | `apps/cli/tests/tool_loop.rs::bg_start_print` replays `bg-start-1-print.json` and `bg-start-2-print.json` (request count, stdout sequence) | matches |
| R28 | `apps/cli/tests/tool_loop.rs::background_task_read_print` replays only case `bs-read-running`; its comment leaves `bs-read-ended` out | mismatch 4 |
| R29 | `apps/cli/tests/tool_loop.rs::background_task_stop_print` replays the four cases of `background-task-stop-print.json`; `bk_stop_print` and `bk_stop_shellid_print` replay their fixtures; the aliases are `NUn=["KillShell","KillBash"]` | matches |
| R30 | `chunk-pttehbb1.js`: `persistent:M().optional().default(!1)`, `ws:Te().optional()`, `timeout_ms:T().min(1000).optional().default(y2t)` with `y2t=300000` (`chunk-d822kf2c.js`) | matches |
| R31 | `apps/cli/src/adapters/input/tui/tests/background_footer.rs` replays `shell-turn-footer-120x40.json`, `two-shells-120x40.json` and the shell fixtures; the exit dialog that names the running shells is replayed by `background_footer/exit.rs::exit_dialog` and `exit_and_stop_tasks` (steps 9 and 12 of `bash-process-control-120x40.json`), not by the cited `ctrl_b_moves_the_running_bash_process_and_exit_stops_it`, which is `#[ignore]` (pseudo-console lane) | mismatch 5 |
| R33 | `chunk-2zd4kac9.js`: `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS??wuo`; `chunk-jweyq8hm.js`: "CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=0 to wait indefinitely." | matches |
| R35 | Poll's gate `qA()` in `chunk-tf66pe1g.js` reads `U()`, which is `r.CLAUDE_CODE_POLL_EVENTS===!0`: a user can turn it on | matches |
| R36 | `w1t="McpTaskCheck"` (`chunk-4gskzxye.js`), `pro="McpTaskResumePolling"` and `Ptn="McpTaskShowQuestion"` (`chunk-x7etrjxq.js`); F08 D1 and F11's surface notes leave the tools and their three variables to F12 | matches |
| R38 | `chunk-706v46py.js`: GetTask's definition `name:Kb,searchHint:"check on a background shell command by task ID"` has `isEnabled(){return!1}`; `Kb="GetTask"` (`chunk-2zd4kac9.js`) | matches |
| R39 | `bg-launch-piped.json`: `backgrounded · {short}` with the hint lines, and the idle form `(idle · send a prompt to start)` | matches |
| R45 | `stop-and-kill.json`: `stop abc12345` and `stop` without an id exit 1 with "No session matching 'abc12345'. Run 'claude agents' to list running sessions." | matches |
| R46 | `chunk-06334fgv.js`: "Usage: claude rm <id> [--discard-unpushed <commit>@<worktree-id>]"; `rm-piped.json` | matches |
| R58 | EnterWorktree: `name:Vb,get searchHint(){return`create an isolated … worktree and switch into it`}`, input `po()` (`name`) or `Ja()` (`name` and `path`); ExitWorktree: `action:B(["keep","remove"])` and `discard_changes` | matches |
| R62 | `chunk-ht86dyvc.js`: `--teammate-mode` with `.choices(["auto","tmux","iterm2","in-process"])`; `mbr` the same list (`chunk-ne5qp8e0.js`) | matches |
| R72 | the run notes of 2026-12-18 02:50 give `/__remote-workflow` to F14, whose draft lists it | mismatch 6 |
| R73 | CronCreate (`Qu="CronCreate"`) in `chunk-rz4hgjf2.js` with the gate `FO()`; `SC="CronDelete"`, `Wae="CronList"` (`chunk-ejxvn9mc.js`) | matches |
| R74 | ScheduleWakeup: `name:Na,searchHint:`self-pace the dynamic /loop: …``, `isEnabled(){return!0}`, input `delaySeconds`, `reason`, `prompt`, `stop`, `noop` | matches |
| R76 | the 40 handoff names, `--parent-session-id` ("Parent session ID for analytics correlation") and `taskOutputMaxChars` | matches; boundary item (`CLAUDE_BG_SESSION_PERMISSION_RULES`) |

## Mismatches and fixes

1. **R1's gap named the wrong keys.** It said `name`, `team_name`, `mode`, `isolation` and `cwd` are not compared with the recorded offer, but the recording has no `name`, `team_name`, `mode` or `cwd`, and Ryuzi lacks `model`, `effort` and `isolation`, which it has. Fix: the gap in `ledger.md` now names the three missing properties, Ryuzi's own description, the test's comparison of the property types only, and the four keys with no recording.
2. **`CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS` was in no list.** It matches the D11 filter (it names agents) and turns every built-in agent type off in a non-interactive Session; F11's draft leaves it to F12. Fix: a surface row with its evidence in `chunk-apeq4vjx.js`, owned by R10; R10 and its ledger gap name it. F12 now takes 99 env-var names.
3. **SendFile sits behind a vendor flag.** Its gate is `Yl()&&S("tengu_send_file",!1)`, a feature flag that defaults off and that only the vendor's service can turn on (the run notes' rule for vendor flags, product-parity/D46). Fix: R20 keeps the cross-session messages; the new row R77 withdraws SendFile (`not-copied: not applicable`, product-parity/D46), and the surface rows `SendFile`, `SendFile.files`, `SendFile.message` and `SendFile.to` point to R77. D3 and the ownership section say so; R20's ledger gap no longer names SendFile.
4. **R28 was `delivered` with one of two cases compared.** `background_task_read_print` replays `bs-read-running` only and leaves `bs-read-ended` out, because Ryuzi runs no PostToolUse hook for a background start. Fix: R28 is `partial`, with the fixture and that case in the gap.
5. **R31's exit dialog was proved by an ignored test.** Fix: the proof adds `apps/cli/src/adapters/input/tui/tests/background_footer/exit.rs::exit_dialog` and `exit_and_stop_tasks`, which replay the exit dialog's steps of `bash-process-control-120x40.json`.
6. **`/__remote-workflow` is F14's.** Fix: the surface row is removed, R72 names only `/workflow-launch-exec` and `CLAUDE_WORKFLOW_NAME_ONLY` and says that `/__remote-workflow` is F14's, and the Completeness section counts 9 slash commands.

## The two tools the tool search misses

- **EnterWorktree.** `chunk-706v46py.js` imports `Vb` from `chunk-k45ex6ez.js`, where `var Vb="EnterWorktree"`. Its definition has a getter for `searchHint` ("create an isolated … worktree and switch into it"), `backgrounding:"never"` and `inputSchema(){return zBo()?Ja():po()}`: `po` has `name`, and `Ja` adds `path` ("Path to an existing worktree to switch into instead of creating a new one … Mutually exclusive with `name`."). The surface rows `EnterWorktree`, `EnterWorktree.name` and `EnterWorktree.path` match.
- **ScheduleWakeup.** `chunk-706v46py.js` imports `Na` from `chunk-ejxvn9mc.js`, where `Na="ScheduleWakeup"`. Its `searchHint` is a template literal ("self-pace the dynamic /loop: pick a delay before the next tick, or stop/end/cancel the dynamic loop with stop:true …"), its gate `isEnabled(){return!0}`, and its input schema `Xi` has `delaySeconds`, `reason`, `prompt`, `stop` and `noop`. The five surface rows match.

## Boundary items

Items this family leaves to another family, or that sit in another family's list or in none. The orchestrator settles those in two lists or in none after ticket 21.

| Item | Kind | Where it is | Family that should own it |
|---|---|---|---|
| `/agents` | slash-command | F12 R26 and the F10 draft (R73) | F12 (run notes, 2026-12-18 02:50); F10 drops it |
| `/__remote-workflow` | slash-command | F14 draft (R10); removed here | F14 (run notes, 2026-12-18 02:50) |
| `/fork` | slash-command | F06 R21 | F06 (spec D12); both of its descriptors start a background agent or Session, and F06 names forking in its subjects |
| McpTaskCheck, McpTaskShowQuestion, McpTaskResumePolling and their `task_id` keys | tool, tool-input-key | F12 R36 | F12; F08 D1 and F11's surface notes agree |
| `CLAUDE_CODE_DISABLE_MCP_TASKS`, `CLAUDE_CODE_DISABLE_MCP_TASK_BACKGROUND`, `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS` | env-var | F12 R36 | F12; F11's notes agree |
| `--plan-mode-required` | option | F08 R28 | F08 (first in family order) |
| `--forward-subagent-text`, `CLAUDE_CODE_FORWARD_SUBAGENT_TEXT` | option, env-var | the option in F01; the variable in no list | F01 (records and forwarded text, f01/R27) |
| `--task-budget` | option | F05 | F05 |
| `--append-subagent-system-prompt`, `--append-subagent-system-prompt-file` | option | F07 | F07 |
| `AI_AGENT` | env-var | in no list | F08, as the F12 Completeness section says |
| `CLAUDE_CODE_REPORT_FINDINGS` | env-var | in no list; F08's surface notes leave it to F12 | F08: it makes ReportFindings (f08/R51) take the `"spawn"` path (`chunk-q28p4etq.js`), which is that tool's behaviour, not a sub-agent of this family |
| `CLAUDE_BG_SESSION_PERMISSION_RULES` | env-var | F12 R76; F08's surface notes name F09 | F12 R76: it is one of the handoff names the reference passes to its own background processes; F09 does not list it |
| `CLAUDE_CODE_DISABLE_NESTED_SESSION_ID` | env-var | in no list; F06's notes leave it to F12 | F06 or F11: it changes the Session id of a nested `claude` that a Session's command starts and the gateway's check of it (`chunk-bhgcnx6v.js`, `chunk-c5fsrrt5.js`), not delegated work |
| `CLAUDE_CODE_HOST_WORKTREE`, `CLAUDE_CODE_HOST_WORKTREE_FENCE`, `CLAUDE_CODE_HOST_OWNED_SPAWN_ENV` | env-var | in no list | F13 or F14: host-provided names, with the other `CLAUDE_CODE_HOST_*` names |
| `CLAUDE_SSH_DAEMON_CHILD` | env-var | in no list | F13, as the F12 Completeness section says |
| `/schedule` | slash-command (bundled, not returned by the method) | in no list; F14's notes call it F12's, F12's "Not reached" calls it F14's | F14: it manages cloud routines, with RemoteTrigger (F14) |
| `/loop`, `/batch` | slash-command (bundled, not returned by the method) | in no list | F12: `/loop` is paced by ScheduleWakeup (R74) and CronCreate (R73), `/batch` runs sub-agents in worktrees |
| `task:background`, `chat:killAgents`, the `agents:*` actions | keybinding-action | F02 | F02 |
| `SubagentStart`, `SubagentStop`, `TaskCreated`, `TaskCompleted`, `TeammateIdle`, `WorktreeCreate`, `WorktreeRemove` | hook-event | F10 | F10 |

## Result

After the fixes, `spec.mjs check` reports 0 errors and 0 warnings, and `make docs-check` reports for this folder only the ticket cells that wait for ticket 36 and the old ticket ids in `research/register.md`, which ticket 40 replaces.
