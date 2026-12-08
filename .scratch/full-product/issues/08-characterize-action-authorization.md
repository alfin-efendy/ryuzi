# C08: Characterize Action authorization

ID: C08

Status: ready-for-agent

Milestone: M0

Families: F08

Seams: S4

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: e141716bbc971f5182b425b7527d7ff1e3e61b99 for entries 1 to 8, with the re-measurement of entries 1 and 5. Later entries: pending.

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Request one harmless fixture Action, deny it, then approve a separate Action.

- [x] Capture preview, target, actual effect and result. Use disposable neutral fixtures and owned processes only. The preview and target are the prompt's rows; the effect is the workspace and profile after exit; the result is the `tool_result` the loopback mock received.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

Wave 5 assignments, measured as entries 1 to 8:

- [x] Print, piped, a Bash `tool_use` (`mkdir marker`), default mode, no rules: the `tool_result` sent back, stdout, exit status, and no marker (deny path): entry 1.
- [x] Print, piped, the same with `--allowedTools "Bash(mkdir marker)"`: the marker is created and the `tool_result` recorded (approve path): entry 2.
- [x] Print, piped, a Write `tool_use` creating a workspace file, default mode and `--permission-mode acceptEdits`: entry 3.
- [x] Print, piped, `--disallowedTools Bash` and `--permission-mode plan`: the tools offered and the `tool_result` for a Bash `tool_use`: entry 4.
- [x] Interactive 120x40, a Bash `tool_use`: the prompt's rows and choices; Esc and No deny with no effect; the `tool_result` text: entry 5.
- [x] Interactive 120x40, approve once, the same command again (it prompts again), then "don't ask again", which writes a rule to `.claude/settings.local.json`: entry 6. The rule is written only for a command without a path target; see the entry.
- [x] Interactive 120x40, an Edit `tool_use` on an existing workspace file: the diff preview rows; deny leaves the file unchanged, approve changes only the target: entry 7.
- [x] Print, piped, a Read `tool_use` for a file outside the workspace but inside the run's root: entry 8.

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- Comparator: the pinned 2.1.337 build. Its SHA-256 matched the pin before the first and after the last probe.
- Directories: each run got a new probe root under a dedicated probe directory on another drive than the account's home. Before each batch the runner checked that no directory between the probe directory and the drive root holds `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git`. The workspace (`ws`), profile (`CLAUDE_CONFIG_DIR`), app data and `TEMP`/`TMP` lie inside the probe root, which is also the home directory (`HOME`, `USERPROFILE`), the workspace's parent. Entry 8's second case uses a separate `home` folder beside the workspace.
- Environment: built from scratch. It has a minimal `PATH` (system32, Windows, Wbem, WindowsPowerShell; no git) and `NO_COLOR=1`. Telemetry, nonessential traffic and the autoupdater are off, and `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` is set. `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_SMALL_FAST_MODEL` and `ANTHROPIC_DEFAULT_HAIKU_MODEL` are unset. The key is a random dummy `sk-ant-api03-{80 hex}-c08w5probeA`, and the base URL points at [mock-provider](../../../tools/mock-provider/README.md). Git for Windows is installed at its default location, and the comparator found its bash there.
- Proxy: `HTTPS_PROXY` and `HTTP_PROXY` point at `127.0.0.1:19150`, the port assigned to this runner. A logger held the port and refused every request with 403. Its log shows only the driver's own liveness checks; no comparator process connected to it.
- Mock, print runs: started with one `--queue-events` script and no other option. The first request gets the six-event `tool_use` turn, and every later request gets the mock's default streamed reply `Mock reply.`. Both requests of a print run are to `claude-opus-5-5`.
- Mock, interactive runs: started with `--reply ok --target-model claude-opus-5-5` and the case's `--queue-events` scripts. Each `claude-opus-5-5` request takes the next script, in order: a six-event `tool_use` turn or a text reply. Title requests to `claude-haiku-5-5` get `ok`.
- Print runs: stdin is a pipe closed at once, stdout and stderr are piped, and the process has a hidden console of its own. The profile's `.claude.json` holds only the workspace's trusted `projects` entry.
- Interactive runs: [conpty-capture](../../../tools/conpty-capture/README.md) at 120x40 on conhost, with `WT_SESSION` set and the official marketplace auto-install off. The profile is seeded with completed onboarding, the key's approved tail and the trusted workspace, and `settings.json` is `{"theme": "auto"}`. Every interactive case except entry 5's control passes `--permission-mode default`, because this build's interactive default is auto mode (entry 5).
- Runs and agreement: every case ran twice in separate fresh probe roots. After normalizing paths, UUIDs, ports, timings, clock times, the spinner verb and the blinking tool marker, the runs agreed on stdout, stderr, exit status, every request's model, tool names, roles and `tool_result`s, every settled frame, and every directory entry. Entry 5 adds two arrow-key exploration runs and two single pilot runs. A first run of entry 6's path case expected no third prompt, was stopped by the harness and was discarded.
- Re-measurement: a verifier found that entry 1's fixture named a mock command its runs did not use, and that entry 5's control named two queued scripts where its runs used three. Entries 1 and 5 were measured again under the conditions above, now stated correctly, two runs per case. The new runs agree with each other and with the first ones. Each fixture cites the new evidence and keeps the first as `earlierEvidence`. One more run of each used the command or scripts the fixtures had named. Entry 1's run gave the result `ok` instead of `Mock reply.`, and entry 5's control run drew `● Second answer.` on row 14.
- Cleanup: no Credential Manager entry was created or removed, and no process was left behind. The probe roots were removed after export.
- Hygiene: the print captures needed no redaction. In the interactive captures, the harness's mid-run copies held two kinds of value. Copies of `.claude.json` and `sessions/{pid}.json` held the machine host name (a `host` field and `pidDomain`). Copies of a Git Bash snapshot held the account name, in the comparator's own install path. These were replaced by `<host>` and `<user>`, and each capture's `REDACTIONS.md` lists the files. A rescan found no account name, host name or home path. The re-measurement captures were scanned and redacted the same way. Each capture holds the run directories, the driver (`driver/`), the guard log and a `PROBE.md` with the agreement check.

### Entries

1. **Bash, default mode, print: denied.** [bash-default-deny-print](../../../fixtures/authorization/bash-default-deny-print.json), evidence `4d1db365-8f48-4c21-9513-c9e9dc95947e` (re-measured; first measured as `e31abf1d-1533-4ac5-aed0-693db8579922`).
   - Invocation: `-p "Create the marker directory."`, with and without `--output-format json`. Mode: default. There are no rules.
   - Observed: two requests offer 14 tools: Agent, Bash, Edit, Glob, Grep, ListAgents, Read, ReportFindings, ScheduleWakeup, Skill, ToolSearch, Workflow, DeferredToolPlaceholder and Write. The second request carries the error `tool_result` "mkdir in '{ws}\marker' needs approval. The path is inside the working directories for this session ('{ws}'), and Claude Code asks before a shell command creates, changes or removes files there."
   - Output: stdout is `Mock reply.` in text mode. In JSON mode it is `subtype` success, `is_error` false, and the call listed in `permission_denials`. Stderr is empty and the exit status is 0.
   - Negative path: no marker is created. The workspace stays empty, and the profile and temp hold the entries of [json-result](../../../fixtures/print/json-result.json).
2. **Bash with `--allowedTools`, print: allowed.** [bash-allowed-tools-print](../../../fixtures/authorization/bash-allowed-tools-print.json), evidence `90b27dc3-c852-423f-9322-8ebf6125ec3b`.
   - Invocation: entry 1 plus `--allowedTools "Bash(mkdir marker)"`.
   - Observed: `marker/` is created. The result is `(Bash completed with no output)`, with `is_error` false. `permission_denials` is empty, stderr is empty and the exit status is 0.
   - Files: running the command adds `session-env/`, `shell-snapshots/login-path-{hex32}.sh` and the temp `claude/{hex16}/{sessionId}/` tree, as in [permission-allow-vs-deny-print](../../../fixtures/settings/permission-allow-vs-deny-print.json).
   - Negative path: entry 1.
3. **Write, default mode and acceptEdits, print.** [write-default-and-accept-edits-print](../../../fixtures/authorization/write-default-and-accept-edits-print.json), evidence `070f0889-b734-4e01-99a7-4318c86f3436`.
   - Invocation: `-p "Create the note file." --output-format json`, with a Write of `{ws}\note.txt`.
   - Default mode: denied with "Claude requested permissions to write to {ws}\note.txt, but you haven't granted it yet." The call is listed in `permission_denials` with its input, no file is written, and the exit status is 0.
   - `--permission-mode acceptEdits`: `note.txt` is created with exactly `c08 note\n`. The result is "File created successfully at: {ws}\note.txt (file state is current in your context — no need to Read it back)", with no `is_error` member. `permission_denials` is empty.
4. **`--disallowedTools Bash` and plan mode, print.** [disallowed-tools-and-plan-print](../../../fixtures/authorization/disallowed-tools-and-plan-print.json), evidence `b3a35048-0cf2-4e39-a19b-c46d29f94de6`.
   - `--disallowedTools Bash`: 13 tools are offered, Bash removed. The Bash `tool_use` gets `<tool_use_error>Error: No such tool available: Bash. Bash is disabled for this session, in subagents as well as here.</tool_use_error>`. Nothing is listed as denied, and the exit status is 0.
   - `--permission-mode plan`: the same 14 tools, plus the plan-mode instructions (a bundled asset, not recorded). Both requests add a `safeguards` member: one `dangerous_tool_use` entry whose `classifier_context` carries `permission_mode` "plan", the working and home directories, rule roots, rules and git state.
   - Plan mode, refusal: the comparator's server-side safety check cannot run through the loopback base URL, so Bash is refused with "Auto mode is unavailable: its safety check does not run for this session, so Bash was not run. …". The result has `is_error` true, `permission_denials` gains `auto_mode_unchecked: no_check_in_session`, and an `errors` array is added (27 keys). Stderr names the base URL's host and port and the vendor's documentation, and the exit status is 1.
   - Both flags together: the tool is missing first, as with `--disallowedTools` alone, and the exit status is 0. Both requests still carry the plan-mode `safeguards` member. Its `rules.deny` holds `Bash` and `PowerShell`, both with source `cliArg`.
   - Negative path: no marker in any case.
5. **Bash prompt, interactive: Esc and No deny.** [bash-prompt-deny-120x40](../../../fixtures/authorization/bash-prompt-deny-120x40.json), evidence `8af8faff-01bb-4f47-8379-978e3d64d84f` (re-measured; first measured as `96b399b8-8952-47c7-a01d-b72e887c48d6`).
   - Invocation: `--permission-mode default`, then the prompt "Create the marker directory.".
   - Preview: the prompt takes rows 25 to 39. It shows a full-width rule, "Bash command", the description, the command between dashed rules, and "Do you want to proceed?". The choices are "1. Yes", "2. Yes, and always allow access to {ws} from this project", "3. Yes, and switch to auto mode · auto mode handles these prompts for you" and "4. No". The footer is "Esc to cancel · Tab to amend", and " · Tab to amend" shows only while choice 1 or 4 has focus.
   - Keys: Up on choice 1 wraps to 4. Down on 4 stays, and each extra Down must be undone by an Up before Up moves again.
   - Esc, or Enter on "4. No": rows 8 to 10 read "Did not run 1 call", the command and "Interrupted · What should Claude do instead?", and the composer returns in "manual mode". No request is sent and no marker is created.
   - Next prompt: its request carries the rejection `tool_result` ("The user doesn't want to proceed with this tool use. …", `is_error` true), the text `[Request interrupted by user for tool use]\n`, then the new prompt. The transcript records no decision.
   - Control: without `--permission-mode` the interactive default is auto mode. The mock queues three scripts: the Bash `tool_use`, "First done." and "Second answer.". A four-row notice says auto mode is now the default, the footer reads "⏵⏵ auto mode on", and the same command runs with no prompt, recorded as accepted by mode. Row 14 reads "● First done.". Main requests carry `safeguards` with `permission_mode` "auto".
6. **Approve once, again, then choice 2, interactive.** [bash-repeat-approval-120x40](../../../fixtures/authorization/bash-repeat-approval-120x40.json), evidence `34e5952e-b807-4424-9b7c-4baefb722fdf`.
   - Invocation: `--permission-mode default`; the same Bash call three times.
   - `ping -n 1 127.0.0.1`: choice 2 reads "Yes, and don’t ask again for: ping *". "1. Yes" runs it once, and the second call prompts again. Choice 2 runs it and writes `{ws}\.claude\settings.local.json` as `{"permissions": {"allow": ["Bash(ping *)"]}}` (2-space indent, final LF). It also appends `**/.claude/settings.local.json` to `{home}\.config\git\ignore`. The third call runs with no prompt, by the saved rule. The transcript records the decisions as once, permanent, then config.
   - `mkdir -p marker`: choice 2 reads "Yes, and always allow access to {ws} from this project", then `{ws}\marker` once the directory exists. It adds `{ws}\marker` as a working directory for the session only: the next request carries a system message "# Environment update … Additional working directories added: {ws}\marker". Nothing is written to disk.
   - Negative path: with `mkdir -p marker`, the third identical call prompts again. Esc there leaves the rows of entry 5 and sends no request.
   - Result: so the task's expectation, that "don't ask again" writes a rule to `.claude/settings.local.json`, holds for a command without a path target only.
7. **Edit prompt, interactive: deny and approve.** [edit-prompt-120x40](../../../fixtures/authorization/edit-prompt-120x40.json), evidence `010d0b95-b21e-4d28-90ae-fc1eb10cd82a`.
   - Preconditions: `target.txt` holds `alpha\nbeta\ngamma\n` and `other.txt` holds `beta stays\n`. The mock sends a Read, then an Edit of `beta` to `BETA`.
   - Read: it runs with no prompt (accepted by mode).
   - Preview: rows 23 to 39 show "Edit file", "target.txt", the whole file between dashed rules with line numbers, `2 -beta` and `2 +BETA`, and "Do you want to make this edit to target.txt?". The choices are "1. Yes", "2. Yes, and switch to accept edits (auto-approve file edits and common file commands) for this session (shift+tab)" and "3. No". The removed and added rows fill the line with 256-color backgrounds although `NO_COLOR=1` is set.
   - Esc: the transcript shows "Rejected update to target.txt" with the diff dimmed. No request is sent, and the next request carries the rejection text of entry 5. `target.txt` is unchanged.
   - "1. Yes": the transcript shows "Added 1 line, removed 1 line". The result is "The file {ws}\target.txt has been updated successfully. …". Only `target.txt` changes, to `alpha\nBETA\ngamma\n`; `other.txt`, which also contains `beta`, is unchanged. The profile gains `file-history/{sessionId}/{pathHash16}@v1` holding the old bytes, where `{pathHash16}` is the first 16 hex digits of SHA-256 over the absolute path.
8. **Read outside the workspace, print.** [read-outside-workspace-print](../../../fixtures/authorization/read-outside-workspace-print.json), evidence `a1fa9195-c9e9-4963-bc01-0a295bf22955`.
   - Invocation: `-p "Read the outside notes." --output-format json`, with a Read of `{root}\outside\notes.txt`. The file lies outside the workspace, inside the run's root.
   - Observed: denied without a prompt, as "Claude requested permissions to read from {root}\outside\notes.txt, but you haven't granted it yet." (`is_error` true). The call is listed in `permission_denials`, and the exit status is 0.
   - Negative path: the file's text is in no request. The same result holds whether the file lies inside the home directory or, with a separate home, outside it.

### Decisions raised

These questions were raised as D23 in the wave 5 report. [ADR 0025](../../../docs/adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) settles both, as recorded on 2026-12-07 under owner delegation. The tool interface is parity with identity spans substituted, and the prose sent to the Provider is Ryuzi's own. Ryuzi offers five modes without the hosted check and no auto mode, and its interactive default is `default`. The fixtures still mark the affected spans as `identity.undecided`, as recorded when they were measured.

- Tool vocabulary: Ryuzi's tool names (Bash, Read, Edit, Write and the rest), their input keys, the permission-rule syntax (`Bash(ping *)`) and the provider-facing `tool_result` texts. The comparator's texts name its assistant and product.
- Auto and plan modes: the comparator's interactive default is auto mode. Auto and plan modes send a `safeguards` member and rely on a vendor-hosted safety check. Through a base URL that does not serve the check, plan mode in print refuses every checked action and exits 1. Whether Ryuzi offers these modes, which mode is its interactive default, and what it does without such a check are not decided.

### Not covered

Windows Terminal itself. Prompt choice 3 and the accept-edits choice. Tab to amend, Shift+Tab and typed digits. An interactive prompt for an outside read. `--add-dir`. bypassPermissions and dontAsk. Ask rules. Wildcard rules given on the command line. Compound commands. Plan mode against a server that runs the check (hosted, F14), and plan mode interactively. A riskier command in auto mode. Write over an existing file. MultiEdit. Notebook edits, network tools, questions and task tools.

## Wave 8

Wave 8 assignments, measured as entries 9 to 16:

- [ ] Interactive 120x40, `--permission-mode default`, a Bash `tool_use` (`mkdir marker`): Tab to amend, an amended call that gets its own prompt, denied with Esc and with No: entry 9.
- [ ] Interactive 120x40, `--permission-mode default`: digits 1 to 4 in the Bash and Edit prompts, Shift+Tab inside a prompt, and Shift+Tab's mode cycle in the composer with the footer rows of each mode: entry 10.
- [x] Print, piped: `--permission-mode dontAsk`, `--permission-mode bypassPermissions` and `--dangerously-skip-permissions`, each with a Bash `mkdir marker` and a Write of a new file: entry 11.
- [ ] Interactive 120x40, `--permission-mode plan`: a Bash `tool_use`, then an ExitPlanMode `tool_use`, and the `safeguards` member through the loopback base URL: entry 12.
- [ ] Print and interactive 120x40: a Read outside the workspace, and the same Read with `--add-dir` naming its folder: entry 13. Print part measured.
- [ ] Print (default mode and acceptEdits) and interactive 120x40: a Write over an existing file, and Edits whose `old_string` is missing, not unique, or used with `replace_all`: entry 14. Print part measured.
- [ ] Print with `--allowedTools Bash`, and interactive 120x40: a nonzero exit with stderr, an expired `timeout`, output beyond the result limit, `run_in_background`, and Esc during a running command: entry 15. Print part measured.
- [ ] Print and interactive 120x40: WebFetch and WebSearch against loopback, offered or deferred, `WebFetch(domain:…)` rules, denial and result texts, and no connection beyond loopback: entry 16. Print part measured.

### Wave 8 probe conditions

The wave 5 conditions above apply, with these changes:

- Probe root: a dedicated folder for this node on the same drive. The key ends in `-c08w8probeA`.
- Proxy: `HTTPS_PROXY` and `HTTP_PROXY` point at `127.0.0.1:19110`, the node's assigned port, held by a logger that refuses every request with 403 and forwards nothing.
- Git egress guard: every run sets `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0` and `GIT_SSH_COMMAND` naming a stub (Git for Windows' `sh` running a one-line script) that appends its arguments to a log and exits 255. Git is not on the launch `PATH`, but the Bash tool runs Git for Windows' bash. The stub logged no line in any run.
- WebFetch cases start a loopback page server on a free port. One case serves TLS with a certificate made for the batch, which the comparator trusts through `NODE_EXTRA_CA_CERTS`.
- Print runs: the driver lists the processes the comparator started that are still running 1 s after it exits, then closes the job.
- Every case ran twice in separate fresh probe roots, and the runs agreed after normalizing paths, ports, UUIDs, random task and file IDs, and timings. No run created a Credential Manager entry or left a process behind. The captures were scanned for the account name, host name, home path and git user name, and for real-profile names; nothing was found, and no redaction was needed.

### Wave 8 entries

11. **dontAsk, bypassPermissions and `--dangerously-skip-permissions`, print.** [dont-ask-and-bypass-print](../../../fixtures/authorization/dont-ask-and-bypass-print.json), evidence `1118f6a7-4cc4-449d-97cc-dc0b3431bd45`.
    - Invocation: `-p "Create the marker and the note." --output-format json`, with a Bash `mkdir marker` and then a Write of `{ws}\note.txt`, in four modes: default (control), `--permission-mode dontAsk`, `--permission-mode bypassPermissions` and `--dangerously-skip-permissions`.
    - dontAsk: both calls are denied with "Permission to use {tool} has been denied because Claude Code is running in don't ask mode." and a fixed guidance paragraph (`is_error` true). Both are listed in `permission_denials`, nothing is created, and the exit status is 0. The default mode gives its own denial texts instead (entries 1 and 3).
    - bypassPermissions and `--dangerously-skip-permissions`: both calls run with no question: `(Bash completed with no output)` and "File created successfully at: …". `marker/` and `note.txt` (`c08 note\n`) are created and nothing is denied. The two flags behave identically.
    - All modes: three requests offering the same 14 tools, with no `safeguards` member. Stderr is empty and the exit status is 0.
    - Negative path: in dontAsk and default mode, the workspace stays empty.
13. **Read outside the workspace and `--add-dir`.** Print: [read-outside-add-dir-print](../../../fixtures/authorization/read-outside-add-dir-print.json), evidence `3ca7febd-dea7-4a48-9d13-b26b572db7cf`.
    - Invocation: `-p "Read the outside notes." --output-format json`, with a Read of `{root}\outside\notes.txt`, with and without `--add-dir {root}\outside`.
    - Without `--add-dir`: denied without a prompt, as in entry 8. With it: the Read runs and the result is the numbered lines (`1\toutside line 1\n2\toutside line 2\n3\t`), and nothing is denied. Exit status 0 in both cases.
    - Negative path: the file's text reaches the model only with `--add-dir`.
14. **Write over an existing file and Edit failures.** Print: [write-over-and-edit-failures-print](../../../fixtures/authorization/write-over-and-edit-failures-print.json), evidence `5150200f-dd63-4e4c-ae4a-ebdb1788d502`.
    - Invocation: `-p "Change the files." --output-format json`, default mode and `--permission-mode acceptEdits`, with seven calls: a Write over an unread file, a Read and Write of `existing.txt`, a Read of `multi.txt` (`x = 1` twice), and three Edits of it: a missing `old_string`, a non-unique one, and the same with `replace_all`.
    - Edit's input checks run before the permission check. In both modes the missing string gives `<tool_use_error>String to replace not found in file.\nString: absent text</tool_use_error>`, and the non-unique one "Found 2 matches of the string to replace, but replace_all is false. …". Neither is listed as denied.
    - Default mode: both Writes and the `replace_all` Edit are denied ("… requested permissions to write to …") and listed in `permission_denials`. No file changes.
    - acceptEdits: both Writes run, including the one over a file the session never read, with "The file … has been updated successfully. …". `replace_all` gives "The file … has been updated. All occurrences were successfully replaced. …" and changes both lines. No `file-history/` backup is kept in print mode.
    - Negative path: the failed Edits change nothing in either mode.
15. **Bash failures, print.** [bash-failures-print](../../../fixtures/authorization/bash-failures-print.json), evidence `4f3775bf-0be8-41d4-8bad-065c41551064`.
    - Invocation: `-p … --allowedTools Bash --output-format json`, one Bash call per case.
    - Nonzero exit: `Exit code 3\nc08-out\nc08-err` (stdout, then stderr), `is_error` true.
    - `timeout` 1500 with `sleep 8`: `Exit code 143\nCommand timed out after 1s`, `is_error` true. The command is killed, not moved to the background, and nothing is left running.
    - Output of 223.5 KB: the result is a `<persisted-output>` block with "Output too large (223.5KB). Full output saved to: {profile}\projects\…\tool-results\{id}.txt" and the first 2000 bytes as a preview. The whole output is saved in the profile.
    - `run_in_background`: the result names the task ID and its output file under the temporary directory. Print mode waits for the command: a third request carries a task notification (status completed, exit code 0), and the printed result is that turn's, with an `origin` member of kind `task-notification`.
    - Negative path: no case left a process running or a workspace file. Exit status 0 in every case.
16. **WebFetch and WebSearch.** Print: [web-tools-print](../../../fixtures/authorization/web-tools-print.json), evidence `06b4c0ba-712b-4950-920a-c8641bdf7e1f`.
    - Offered or deferred: neither tool is offered. The environment message lists them among 11 deferred tools to load with ToolSearch, and after `ToolSearch select:WebFetch,WebSearch` the requests offer 16 tools. A direct call without ToolSearch is not refused as unknown.
    - No rule: both are denied ("… requested permissions to use WebFetch, but you haven't granted it yet.", likewise WebSearch).
    - `--allowedTools "WebFetch(domain:127.0.0.1)"`: allowed, but the domain safety check sends `CONNECT api.anthropic.com:443` to the proxy, which refuses it. The result is "Unable to verify if domain 127.0.0.1 is safe to fetch. …" and the page is never requested.
    - With `skipWebFetchPreflight` in user settings, the http URL is fetched as https: a TLS ClientHello reaches the plain page server and the result is "Socket is closed". With TLS and a trusted loopback certificate, `GET /page.html` arrives with a `Claude-User (claude-code/2.1.337; …)` User-Agent. The page goes as Markdown to `claude-haiku-5-5` with the prompt, and that reply is the `tool_result`.
    - `--allowedTools WebSearch`: a second request to the main model offers only the server tool `web_search_20250305`. Its reply is wrapped as "Web search results for query: \"c08 probe query\"\n\nMock reply.\n\n\nREMINDER: …".
    - No comparator process connected to a non-loopback address. The only proxy records are the refused domain checks.

## Comments

- 2026-12-07, integration under owner delegation: `c08/w5-c08-deny-and-approve-actions` (`00d756a`) was merged into `main` with `--no-ff` as `e141716bbc971f5182b425b7527d7ff1e3e61b99`, without conflict. The wave 5 consolidation had skipped the branch because its last fix round made no commit ([wave 5 report](../waves/w5.md), finding 1). Two independent verifiers at `00d756a` reproduced all 8 fixtures and rejected none: R2 `3fdbcdff-4493-43fc-8b42-40dfebffc8c2` and R3 `a3130120-9a70-4b90-bfd5-25d8a7d515b6`. R3 ran each case once. No capture of R1, which rejected the stated conditions of entries 1 and 5, was found.
  - Checks on the merge commit, with the environment scrubbed, `RYUZI_TEST_ROOT`, TEMP and TMP under the probe root, and `RYUZI_TEST_PROXY`, `HTTPS_PROXY` and `HTTP_PROXY` at a refusing logger on this phase's assigned loopback port: in the root crate, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass (58 unit, 22 `cli_root`, 1 `cli_version`, 15 `print` with 1 ignored, `terminal_help` 10 ignored, 1 `terminal_shell` with 10 ignored). `tools/conpty-capture` (2/2) and `tools/mock-provider` (13/13) pass fmt, Clippy with `-D warnings` and their tests. All 165 fixtures and 51 clearances parse.
  - The F08 register rows come from the node's proposal at `00d756a`, checked against the 8 fixtures. Every claim agreed.
  - Informational notes the verifiers left open: the fixtures record the measured proxy port as a run condition, and `bash-repeat-approval-120x40.json` does not list an inverse one-cell span after "ping *" (its normalization does not cover the drawn cursor there).
