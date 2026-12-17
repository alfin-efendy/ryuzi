# Verification: F13 host handoff

The second agent's check of the draft (R10 of the docs-restructure-parity-audit spec), on 2026-12-18. The agent started with a fresh context and read only this folder, the reference (the `modules/` folder of the reference build 2.1.337, searched, never run) and the code of the repository, before it read the first author's report. It merged the integration tip first (the amended root spec with D45 and D46, and the approved F01 to F09 specs) and applied the run's ownership rules for the family verifiers and the orchestrator's ruling for this ticket.

## Method

- Every reference evidence quote of `spec.md` and `research/surface.md` (84 before the fixes, 80 after) was searched as fixed text in the chunk it names. All were found.
- Each requirement row was read against the reference code around its quotes, and against the code it names in "Current state".
- D45: F13 lists no subcommand option. D46: none of `/copy`, `/ide` and `/desktop` is registered disabled (`/desktop` has a conditional `isEnabled`, `/ide` and `/copy` none), so no item is `not-copied: not applicable`. The vendor-flag rule withdraws no item: every row's gate is a variable, a setting, an option or the platform.
- The 45 items of `run/surface-duplicates.tsv` were compared with this list. Three are F13's (`CLAUDE_CODE_DESKTOP_PLUGIN_INSTALL_FRAMES`, `CLAUDE_CODE_DESKTOP_SKILLS_PLUGIN_DIR`, `CLAUDE_CODE_DESKTOP_SKILL_SWITCHES`); they stay. No other duplicate is in this list.
- `/copy` stays F13's; F06 (its D5) and F02 (its verification) agree.
- Ledger: no row cites a test or a fixture. Every `in` row is `unmeasured` with a gap, so no cited test had to be checked against a fixture.

## Rows checked

All 15 requirement rows, and 12 surface rows: 27 rows. The first author named R6 (a missing terminal gives status 1, read and not measured) and the split of the desktop host variables as its weakest points; they were checked first.

| Row | Checked against | Result |
|---|---|---|
| R6 | `chunk-x2q84p4s.js`: `se` (the handler), `F` (the Windows terminal choice), `E` and `b` (the launch) | mismatch 1 |
| `TERMINAL` | `chunk-x2q84p4s.js`: `A`, the Linux choice; Windows never reads it | mismatch 1 |
| `No terminal emulator detected` | `chunk-x2q84p4s.js`: `y`; `M` returns null only on Linux | mismatch 1 |
| R14 | `chunk-7azygd57.js`: the desktop setters; `chunk-z3w6qp6z.js`, `chunk-jr8btpsj.js`, `chunk-jweyq8hm.js`, `chunk-c1zz3xbf.js`, `chunk-epp9py4g.js`, `chunk-0g8ftcwj.js`, `chunk-apeq4vjx.js` | mismatch 2 |
| `CLAUDE_CODE_HOSTED_DESKTOP` | `chunk-3ttvc3vm.js`: read only as a member of the set of host and remote environment markers | mismatch 2 |
| `CLAUDE_CODE_DESKTOP_PLUGIN_INSTALL_FRAMES`, `..._SKILLS_PLUGIN_DIR`, `..._SKILL_SWITCHES` | `chunk-7azygd57.js`: set from the variables in the host start-up; the orchestrator's ruling gives them to F13 | mismatch 2 (the row note) |
| R1 | `chunk-sh96k28f.js`: `Wt`, the messages for no reply, a bad N and an N past the last reply; `crates/ryuzi-engine/src/domain/command.rs`: `copy` listed, no handler | matches |
| R2 | `chunk-sh96k28f.js`: `ge`, the picker with "Full response", each block, "Always copy full response" and the `w` row action | mismatch 3 |
| R3 | `chunk-fkfff33e.js`: `vUt`; `chunk-g2fmx5fx.js`: `b0e`, `dG`, `ct` | mismatch 4 |
| R4 | `chunk-g2fmx5fx.js`: `probe`, wl-copy, then xclip or xsel when `DISPLAY` is set, then the addon | matches |
| R5 | `chunk-e0vrc82c.js`: `lMl`; `chunk-a14k6j9k.js`: called from housekeeping when `nl()`, the interactive launch | mismatch 5 |
| R7 | `chunk-x2q84p4s.js`: `u`, the launch arguments `--deep-link-origin`, `--deep-link-repo`, `--deep-link-last-fetch`, `--deep-link-cwd-b64`, `--prefill-b64`; `apps/cli/src/adapters/input/cli/hidden.rs` | matches; wording changed by mismatch 6 |
| R8 | `chunk-apeq4vjx.js`: the `ide` descriptor, hidden when a desktop host runs it; `chunk-qxc8x148.js`: the empty `/ide open` message | matches |
| R9 | `chunk-brc4am3v.js`: `esn`, which also connects when started in a supported editor's terminal | mismatch 7 |
| R10 | `chunk-brc4am3v.js`: `Eri` and `DAa` | matches |
| R11 | `chunk-brc4am3v.js`: the lock file scan, `bri` (`CLAUDE_CODE_IDE_SKIP_VALID_CHECK`, `CLAUDE_CODE_SSE_PORT`), `Oe` (`CLAUDE_CODE_IDE_HOST_OVERRIDE`), `Zme` (`FORCE_CODE_TERMINAL`) | matches |
| R12 | `chunk-9mrg4cy5.js`: `diffTool` and `openDiff`; `chunk-brc4am3v.js`: `ide_connected`, `closeAllDiffTabs`; `chunk-apeq4vjx.js`: `getDiagnostics` | matches |
| R13 | `chunk-apeq4vjx.js`: the `desktop` descriptor, alias `app`, enabled by `zon()`; `chunk-ht86dyvc.js`: `--desktop` with `--continue` or `--resume`; `crates/ryuzi-engine/src/domain/command.rs`: `desktop` in `UNLISTED` | matches |
| R15 | `chunk-x2q84p4s.js`: `A` (Linux) and `S` (macOS) | added by mismatch 1 |
| `--ide`, `--desktop`, `--deep-link-*` | the run's ownership rules: every root option is F01's | mismatch 6 |
| Current state | `apps/cli/src/adapters/input/cli/help.rs` lists `--desktop` beside `--ide`; `crates/ryuzi-engine/src/adapters/output/process.rs`: `copy_to_clipboard`, called by the export dialog and the `/connect` screen | mismatch 8 |

## Mismatches and fixes

1. **R6 described the terminal choice of Linux.** The reference reads `TERMINAL` only on Linux (`A`), and on Windows always finds a terminal: Windows Terminal, PowerShell 7, Windows PowerShell, else the Command Prompt (`F`). "Couldn't open a terminal" on Windows follows a terminal program that fails to start, and "No terminal emulator detected" is logged only where `M` returns null (Linux). The draft's R6 acceptance example ("no terminal program on the machine") cannot occur on Windows. Fixed: R6 names the Windows choice, the git address refusal and a failed start; the acceptance example uses a terminal program that fails to start; the new row R15 (`deferred: further platforms phase`, spec D10) owns the Linux and macOS choice, with `TERMINAL` and `No terminal emulator detected` moved to it in the surface list.
2. **R14's list missed what some variables do.** `CLAUDE_CODE_HOSTED_DESKTOP` is read only as a host marker, and the three `CLAUDE_CODE_DESKTOP_*` skill and plugin variables are skills and plugins variables that the orchestrator gave to F13, while the row note said such variables belong to F10. Fixed: R14 names the hosted desktop marker, the skill switches and the plugin install frames, and the note says which three variables F13 keeps over F10.
3. **R2 left out the picker's `w` action.** Each picker row can be written to a file with `w`. Fixed: R2 names it.
4. **R3 and the behaviour bullet described a fall-through.** The reference writes the native clipboard, loads the tmux buffer inside tmux and writes OSC 52 to the terminal in the same copy; the notice names the path predicted for the platform (`b0e`), and `none` when that is OSC 52 and no sequence was written. The draft said a failed native copy falls to the next path. Fixed: R3 and the bullet under "Behaviour, edge cases and errors".
5. **R5 said every failed registration waits.** Only a failure for lack of permission or space (`EACCES`, `ENOSPC`) writes the marker; the registration runs only in an interactive launch and is skipped when the handler is already registered. Fixed: R5 and the behaviour bullet.
6. **Root options were listed by F13.** The run's ownership rules give every root option to F01, and a family that uses one does not list it. Fixed: the six option rows are removed from the surface list; R7, R9 and R13 name the options as F01's; spec D9 and "Ownership in this family" say so; the completeness statement counts none.
7. **R9 missed the editor terminal.** `esn` also connects when Ryuzi's counterpart starts in a supported editor's terminal (`Zme`). Fixed: R9 names it.
8. **Current state named only `--ide` in Ryuzi's help.** `--desktop` is there too. Fixed.

## Boundary items

| Item | Kind | Family that should own it | Why |
|---|---|---|---|
| `--ide`, `--desktop`, `--deep-link-origin`, `--deep-link-repo`, `--deep-link-last-fetch`, `--deep-link-cwd-b64` | option | F01 | root options; R9, R13 and R7 own their effect. F01's approved surface list does not hold them |
| `--prefill-b64` | option | F01 | the deep link launch passes it; F02's R51 owns the draft it fills |
| `--chrome`, `--no-chrome` | option | F01 (effect F14) | root options of the browser capability |
| `--await-claim`, `--hold-repository-while-parked` | option | F01 (effect F11) | root options a programmatic host sends |
| `--host-auth-is-org-sign-in` | option | F01 (effect F04) | root option of sign-in |
| `/terminal-setup` | slash-command | F02 | f02/R63 |
| `selection:copy`, `chat:externalEditor`, `chat:imagePaste`, `app:toggleTerminal` | keybinding-action | F02 | every keybinding action is F02's |
| `copyOnSelect`, `diffSidebarOpen`, `externalEditorContext` | setting-key | F02 | the screen and the composer |
| `CURSOR_TRACE_ID`, `VSCODE_GIT_ASKPASS_MAIN`, `GNOME_TERMINAL_SERVICE` | env-var | F02 | terminal identification (f02/R64) |
| `CLAUDE_CODE_HOST_SESSION_ID`, `CLAUDE_CODE_HOST_PLATFORM`, `CLAUDE_CODE_HOST_SHOWS_CONNECTION_NOTICE`, `CLAUDE_CODE_HOST_STARTED_AHEAD`, `CLAUDE_CODE_HOST_PROMPT_SUPERSEDES_RECORD`, `CLAUDE_CODE_MCP_APPS_HOST`, `CLAUDE_CODE_TERMINAL_MCP_TOOLS` | env-var | F11 | the programmatic host and tool servers |
| the `CLAUDE_CODE_HOST_*` names of sign-in, worktrees and scheduling, skills and plugins catalogs, settings and trust, permission streaks, artifacts and remote tools, and update | env-var | F04, F12, F10, F09, F08, F14, F15 | listed by name under "Not reached" in `surface.md` |
| `CLAUDE_CODE_COWORK_GUEST_WRITES_CONFIG` | env-var | F09 | F08's verification offered it to F13 as host detection; it decides whether a guest host writes the configuration, a settings source. Not read further here |
| `CLAUDE_CODE_DESKTOP_PLUGIN_INSTALL_FRAMES`, `CLAUDE_CODE_DESKTOP_SKILLS_PLUGIN_DIR`, `CLAUDE_CODE_DESKTOP_SKILL_SWITCHES` | env-var | F13 (kept) | the orchestrator's ruling; F10 drops them |

## Result

8 mismatches, all fixed. `spec.mjs check` and `make docs-check` were run after the fixes (the ticket's report has the output).
