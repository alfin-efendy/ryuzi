# C10: Characterize Extension lifecycle

ID: C10

Status: ready-for-agent

Milestone: M0

Families: F10

Seams: S5

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Discover a project-owned contribution, activate it, fail its hook, then remove it.

- [ ] Compare registration, activation, errors and cleanup, including built-ins still available after failure.
- [ ] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

Wave 7 assignments, measured as entries 1 to 6:

- [x] Print, piped, mock, trusted workspace: a project `.claude/settings.json` command hook on SessionStart and on UserPromptSubmit, run by a small owned script that logs its stdin. What runs, the JSON on stdin, the order against the request, and what the request carries: entry 1.
- [x] Print, piped, mock with a Bash `tool_use`: PreToolUse exiting 0, 2 (blocking, with stderr) and 1 (non-blocking), and PostToolUse output. The `tool_result`, stdout, stderr and exit status: entry 2.
- [x] Print, piped: a hook that exceeds its timeout, and a hook command that does not exist. The notice, whether the turn proceeds, and the exit status: entry 3.
- [x] Print and interactive 120x40: `--plugin-dir` with a project-owned plugin (one command, one skill, one hook). Registration in the menu and the hook firing; then an invalid manifest: the error notice, with built-ins still listed: entry 4.
- [x] Print, piped: `-p "/name arg"` for a project skill and for a project command using `$ARGUMENTS`. What is sent; and `--disable-slash-commands`: entry 5.
- [ ] Interactive 120x40, offline: the `/hooks` and `/plugin` panels' rows, with no marketplace network: entry 6.

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- Comparator: the pinned 2.1.337 build. Its SHA-256 matched the pin before the first probe and after the last probe of each batch.
- Directories: each run got a new probe root under a dedicated probe directory on another drive than the account's home. Before each batch the runner checked that no directory between the probe directory and the drive root holds `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git`. The workspace (`ws`), profile (`CLAUDE_CONFIG_DIR`), app data and `TEMP`/`TMP` lie inside the probe root, which is also the home directory (`HOME`, `USERPROFILE`) and the workspace's parent.
- Environment: built from scratch. It has a minimal `PATH` (system32, Windows, Wbem, WindowsPowerShell; no git) and `NO_COLOR=1`. Telemetry, nonessential traffic and the autoupdater are off, and `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` is set. `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_SMALL_FAST_MODEL` and `ANTHROPIC_DEFAULT_HAIKU_MODEL` are unset. The key is a random dummy `sk-ant-api03-{80 hex}-c10w7probeA`, and the base URL points at [mock-provider](../../../tools/mock-provider/README.md). `C10_HOOK_LOG` names the folder where the owned hook script logs; only that script reads it. Git for Windows is installed at its default location, and the comparator found its bash there and ran every command hook with it.
- Hooks: the project hooks run `bash .claude/hooks/c10-hook.sh <event> <action>`, an owned script given in full in [session-start-and-prompt-submit-hooks-print](../../../fixtures/extensions/session-start-and-prompt-submit-hooks-print.json). It writes its stdin, working directory, project and plugin variables, environment names, start and end times and exit status to the log folder, then prints and exits as its action says.
- Proxy: `HTTPS_PROXY` and `HTTP_PROXY` point at `127.0.0.1:19160`, the port assigned to this runner. A logger held the port and refused every request with 403. In print runs no comparator process connected to it.
- Print runs: stdin is a pipe closed at once, stdout and stderr are piped, and the process has a hidden console of its own inside a kill-on-close job object. The profile's `.claude.json` holds only the workspace's trusted `projects` entry. The mock is started with no option (every request gets `Mock reply.`), or for entry 2 with one `--queue-events` script whose first response is a Bash `tool_use` of `mkdir marker`.
- Interactive runs: [conpty-capture](../../../tools/conpty-capture/README.md) at 120x40 on conhost, with `WT_SESSION` set. The profile is seeded with completed onboarding, the key's approved tail and the trusted workspace, and `settings.json` is `{"theme": "auto"}`. No `--permission-mode` is passed, so sessions start in this build's interactive default, auto mode. The mock runs with `--reply ok --target-model claude-opus-5-5 --respond "reply:Mock reply."`: `claude-opus-5-5` gets `Mock reply.` and the naming request to `claude-haiku-5-5` gets `ok`. Interactive runs did connect to the proxy logger, which refused each request: `downloads.claude.ai:443` at start, and `api.anthropic.com:443` and `storage.googleapis.com:443` when `/plugin` opened.
- Runs and agreement: every case ran twice in separate fresh probe roots. After normalizing paths, UUIDs, ports, timings, clock times and hook durations, the runs agreed on stdout, stderr, exit status, every request's model, tool names, roles, texts and `tool_result`s, every hook's stdin, working directory, variables and environment names, the processes left in the job at exit, and every directory entry. Interactive runs agreed on every settled snapshot's rows, cursor visibility and reverse-video spans, except one snapshot of entry 4 (see there). Exploration runs came first and are not evidence.
- Cleanup: no Credential Manager entry was created or removed (target names compared before and after each run). No process outlived the job; entry 3's timeout runs left one, which the job ended. The probe roots were removed after export.
- Hygiene: each capture was scanned for the account name, the host name, the account's home path and the names of the real profile's contents. The print captures needed no redaction. In the interactive captures, the harness's mid-run copies of `.claude.json` and `sessions/{pid}.*` held the host name (`host` and `pidDomain`); it was replaced by `<host>`, and each capture's `REDACTIONS.md` lists the files. Each capture holds the run directories, the driver (`driver/`), the guard log, `REDACTIONS.md` and a `PROBE.md` with the agreement check.

### Entries

1. **SessionStart and UserPromptSubmit command hooks, print.** [session-start-and-prompt-submit-hooks-print](../../../fixtures/extensions/session-start-and-prompt-submit-hooks-print.json), evidence `42ab0e4c-cff0-4c5e-b593-0435db0b5f2d`.
   - Invocation: `-p "Reply with one line."`; with `--output-format stream-json --verbose`; and with `--include-hook-events` added. Mode: default, trusted workspace. Precondition: `.claude/settings.json` declares one command hook on each event, both with action `ok` (one stdout line and one stderr line, exit 0).
   - What runs: the SessionStart hook, then the UserPromptSubmit hook, then the one request. Both run in the workspace with Git Bash. SessionStart's stdin is the compact JSON `{session_id, transcript_path, cwd, hook_event_name: "SessionStart", source: "startup"}` and one LF; UserPromptSubmit's is `{session_id, transcript_path, cwd, prompt_id, permission_mode: "default", hook_event_name, prompt}`. `transcript_path` is the session file under the profile's `projects/{projectKey}/`.
   - Environment: the comparator's own environment, the dummy key included, plus `CLAUDE_PROJECT_DIR` (forward slashes), `CLAUDECODE=1`, `CLAUDE_CODE_ENTRYPOINT=sdk-cli`, `CLAUDE_CODE_SESSION_ID`, `CLAUDE_PID` and nine other names that the fixture lists. Only SessionStart gets `CLAUDE_ENV_FILE`, `{profileDir}\session-env\{sessionId}\sessionstart-hook-0.sh`; the folder is created, the file is not.
   - The request: its system-role message starts `SessionStart:startup hook success: c10 SessionStart stdout line` and ends with `UserPromptSubmit hook success: c10 UserPromptSubmit stdout line` before the date line. The prompt is unchanged. Neither hook's stderr is sent anywhere.
   - Output: stdout `Mock reply.`, stderr empty, exit status 0. In stream-json the SessionStart hook's `hook_started` and `hook_response` records (with `output`, `stdout`, `stderr`, `exit_code` 0, `outcome` success) come before `system/init`. The UserPromptSubmit hook's records appear only with `--include-hook-events`, also before `system/init`.
   - Negative path: entry 3.
2. **PreToolUse exit 0, 2 and 1, and PostToolUse, print.** [tool-use-hooks-print](../../../fixtures/extensions/tool-use-hooks-print.json), evidence `82a02a0f-d272-45e7-a14a-7a2931b570ed`.
   - Invocation: `-p "Create the marker directory." --allowedTools "Bash(mkdir marker)"`, with `--output-format json` and with `--output-format stream-json --verbose --include-hook-events`. Precondition: a PreToolUse hook and a PostToolUse hook, both with matcher `Bash`.
   - Stdin: PreToolUse gets the UserPromptSubmit members plus `effort` `{"level":"medium"}`, `tool_name`, `tool_input` and `tool_use_id`; PostToolUse adds `tool_response` (`stdout`, `stderr`, `interrupted`, `isImage`, `noOutputExpected`) and `duration_ms`.
   - Exit 0: the call runs and `marker/` is created. The result is `(Bash completed with no output)`, `is_error` false, and PostToolUse runs. Neither hook's output reaches a request or the comparator's own streams.
   - Exit 2: the call does not run and PostToolUse does not run. The `tool_result` is `PreToolUse:Bash hook error: [bash .claude/hooks/c10-hook.sh PreToolUse block2]: c10 PreToolUse blocked by exit 2\n`, `is_error` true: the hook's stderr, not its stdout. `permission_denials` lists the call, and stream-json's `tool_result_meta` says `refused_by` hook.
   - Exit 1: as exit 0: the call runs and nothing of the hook's output is shown or sent. Only the `hook_response` record (`exit_code` 1, `outcome` error) shows the failure.
   - Output: in every case stderr is empty, the exit status is 0 and the result is `Mock reply.` after two turns.
3. **A hook past its timeout, and a missing hook command, print.** [hook-timeout-and-missing-command-print](../../../fixtures/extensions/hook-timeout-and-missing-command-print.json), evidence `25cc32a6-c8f3-4021-a670-f2e62f56ca7f`.
   - Invocation: `-p "Reply with one line."`, in text and in stream-json with `--include-hook-events`. Precondition: one UserPromptSubmit hook, either the owned script sleeping 5 s with `"timeout": 1`, or the command `c10-no-such-command`.
   - Notice: none. Text mode writes nothing about either failure, and the request carries no hook line. Only the `hook_response` record shows them: `outcome` cancelled, `exit_code` 1 and empty output for the timeout; `outcome` error, `exit_code` 127 and Git Bash's `command not found` line on stderr for the missing command.
   - The turn proceeds: one request with the prompt unchanged, stdout `Mock reply.`, stderr empty, exit status 0.
   - Timing (observed, not bounds): `hook_started` to `hook_response` 1719 to 1794 ms; launch to exit 2.35 to 2.59 s.
   - Leftover: in every timeout run the hook's `sleep.exe` was still running when the comparator exited. The comparator stops waiting for a timed-out hook but does not end its process tree.
4. **`--plugin-dir` with a project-owned plugin, and an invalid manifest, print and interactive 120x40.** [plugin-dir-print](../../../fixtures/extensions/plugin-dir-print.json) and [plugin-dir-120x40](../../../fixtures/extensions/plugin-dir-120x40.json), evidence `9375433b-0a6a-4064-828c-7fec6197e08a`.
   - Invocation: `--plugin-dir ./c10-plugin`, with `-p "Reply with one line."` in text and stream-json, and interactively. Precondition: the workspace holds `c10-plugin/` with `.claude-plugin/plugin.json`, `commands/hello.md`, `skills/c10-plugin-skill/SKILL.md` and `hooks/hooks.json`, whose UserPromptSubmit hook runs the owned script through `${CLAUDE_PLUGIN_ROOT}`.
   - Registration, print: `system/init` lists the plugin first in `plugins` (`source` `c10-plugin@inline`, `version` 0.0.1, the absolute path), before the four built-ins. `c10-plugin:hello` and `c10-plugin:c10-plugin-skill` follow `deep-research` in `slash_commands`. The request's skill listing starts with both.
   - Registration, interactive: `/c10` shows `/c10-plugin:hello` and the skill, each described as `(c10-plugin) …`. The skill's name cell is cut from the left (`…gin-skill (c10-plugin-skill)`). `/` still opens on the built-ins.
   - The hook fires before the request, in print and interactively. It gets `CLAUDE_PLUGIN_ROOT` (the plugin folder) and `CLAUDE_PLUGIN_DATA` (`{profile}/plugins/data/c10-plugin-inline`, created empty), both with forward slashes. The request's system-role message carries `UserPromptSubmit hook success: c10 PluginUserPromptSubmit stdout line`; the line does not name the plugin. Interactively the hook's `permission_mode` is `auto` and `CLAUDE_CODE_ENTRYPOINT` is `cli`.
   - Invalid manifest: no notice on stdout, stderr or the screen at start, the turn proceeds and the exit status is 0. In print, only `system/init`'s `plugin_errors` reports `inline[0]`: "Failed to load plugin: Plugin c10-plugin has a corrupt manifest file at {ws}\c10-plugin\.claude-plugin\plugin.json. JSON parse error: JSON Parse error: Property name must be a string literal". Interactively `/c10` shows `No commands match "/c10"`, and `/plugin` labels its last tab `Errors (1)`. The Installed tab lists `✘ inline[0]  Plugin  couldn't load · 1 error · inline` under "Needs attention"; the Errors tab lists the plugin error and the unreachable Anthropic Directory.
   - Built-ins: `slash_commands` still lists 44 names and `skills` 16 (46 and 17 with the valid plugin), the four built-in plugins are listed, and the interactive menu still opens on the built-ins.
   - Unstable: in one of three invalid-manifest runs the empty-composer hints were back 800 ms after the first `/` was deleted. That snapshot is not compared.
5. **`-p "/name arg"` for a project skill and a project command, and `--disable-slash-commands`, print.** [slash-skill-and-command-print](../../../fixtures/extensions/slash-skill-and-command-print.json), evidence `6799472f-1663-4f9d-b1ce-e11d12d3c789`.
   - Invocation: `-p "/c10-skill alpha beta"` and `-p "/c10-cmd alpha beta"`, each with and without `--disable-slash-commands`, in text and stream-json. Precondition: `.claude/skills/c10-skill/SKILL.md` and `.claude/commands/c10-cmd.md`, both with front matter and `$ARGUMENTS` in the body.
   - Skill: the user message is the attribution reminder, then `<command-message>c10-skill</command-message>`, `<command-name>/c10-skill</command-name>` and `<command-args>alpha beta</command-args>` (one text block), then `Base directory for this skill: {ws}\.claude\skills\c10-skill`, a blank line and the body with `$ARGUMENTS` replaced (`The C10 project skill body. Arguments: alpha beta`).
   - Command: the same three tags for `c10-cmd`, then the body with `$ARGUMENTS` replaced (`The C10 project command body with alpha beta inside.`), with no base-directory line.
   - Registration: both lead `slash_commands`; the skill also leads `skills`. Both lead the request's skill listing.
   - `--disable-slash-commands`: nothing is expanded. The user message starts with a system reminder ("The user's message starts with the slash command /c10-cmd, but no command with that name is available in this session, so it did not run. No slash commands are available in this session. …"), then the attribution reminder, then the prompt unchanged. The Skill tool is not offered (13 tools), the skill listing is gone, and `slash_commands` and `skills` are empty.
   - Output: stdout `Mock reply.`, stderr empty, exit status 0 in every case. Stream-json has no record for the expansion.
