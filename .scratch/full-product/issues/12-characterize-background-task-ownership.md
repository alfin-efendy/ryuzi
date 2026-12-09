# C12: Characterize Background task ownership

ID: C12

Status: ready-for-agent

Milestone: M0

Families: F12

Seams: S4, S5

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

In a disposable workspace, detach owned work, close, attach, inspect logs and stop.

- [ ] Compare owner, observed sequence, outstanding decision, final status and process/worktree cleanup.
- [ ] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

Wave 9 assignments, measured as entries 1 to 8:

- [x] `claude --bg "<prompt>"`, piped, loopback mock: the printed short id, exit status, profile files, the background process left running, and the mock's requests: entry 1.
- [x] `claude agents`, piped, with no background session, with one running and with one that has exited: the list's columns, statuses and ids: entry 2.
- [x] `claude logs <id>` and `logs <part of the name>`, piped, during the Turn and after it: entry 3.
- [x] `claude attach <id>` on a 120x40 pseudo console: the transcript shown, a prompt typed after attaching, detaching, and closing the client while a Turn runs (the background owner continues): entry 4.
- [x] `claude stop <id>` and `kill <id>`: the process tree ends, the conversation is kept, attach reopens it and `--resume` lists it: entry 5.
- [x] `claude rm <id>` on a running session and on an exited one: whether it refuses, the list entry, and the conversation kept: entry 6.
- [ ] `claude --bg --resume <session-id>`: continued under the same id when idle, or a copy with a notice when the session is already running: entry 7 (second batch).
- [ ] `claude --bg -w <name>` in a git repository (local file transport only, behind the git egress guard): the worktree created, `rm` deleting it, and a background session waiting on a permission prompt, as agents, logs and attach show that outstanding decision: entry 8 (second batch).

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- Comparator: the pinned 2.1.337 build. Its SHA-256 matched the pin before the first and after the last probe of each driver invocation.
- Directories: each run got a new probe root under a dedicated probe directory on another drive than the account's home. Before each batch the runner checked that no directory between the probe directory and the drive root holds `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git`. The workspace (`ws`), profile (`CLAUDE_CONFIG_DIR`), app data and `TEMP`/`TMP` lie inside the probe root, which is also the home directory (`HOME`, `USERPROFILE`) and the workspace's parent.
- Environment: built from scratch. It has a minimal `PATH` (system32, Windows, Wbem, WindowsPowerShell; no git), `WT_SESSION` (a fixed dummy GUID) and `NO_COLOR=1`. Telemetry, nonessential traffic and the autoupdater are off; `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` and `CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL=1` are set. The key is a random dummy `sk-ant-api03-{80 hex}-c12w9probeA`, and the base URL points at [mock-provider](../../../tools/mock-provider/README.md). `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0` and `GIT_SSH_COMMAND` (a stub under the probe directory that logs its arguments and exits 255) are always set.
- Proxy: `HTTPS_PROXY` and `HTTP_PROXY` point at `127.0.0.1:19170`, the port assigned to this runner. A logger held the port and refused every request with 403. During the evidence runs only the driver's own liveness checks reached it.
- Profile: seeded with `hasCompletedOnboarding`, `lastOnboardingVersion` 2.1.337, the dummy key's last 20 characters approved and the workspace trusted.
- Piped commands: stdin is a pipe closed at once, stdout and stderr are pipes, and the process has a hidden console of its own. Terminal cases (`attach`, `--resume`) run in [conpty-capture](../../../tools/conpty-capture/README.md) at 120x40, which records every screen, the raw output and the input.
- Mock: `--manual-ticks --target-model claude-opus-5-5 --reply "C12 probe greeting"` with one `--respond reply:...` plan per Turn. Each claude-opus-5-5 stream is held and the driver releases exactly the events of one reply; the session-title, state-classification and label requests get "C12 probe greeting" at once. The negatives runs use `--reply "C12 probe greeting"` only.
- Processes: the background service is created through WMI, outside the client's process tree and job object. The driver follows it through `daemon.lock` (pid and `procStartFt`) and tracks every descendant every 15 ms, with its TCP endpoints.
- Runs and agreement: every scenario ran twice in separate fresh probe roots. After normalizing short ids, session UUIDs, pids, start times, the run directory and the pipe nonce, the runs agreed on every command's exit status, stdout and stderr, every `agents --json` listing and every rendered `logs` row; for terminal cases they agreed on every screen row, buffer and exit status after normalizing spinner rows, durations and clock times, tips, "N seconds ago", sizes and the timed effort hint. One pilot run checked the driver and was deleted.
- Cleanup: no Credential Manager entry was created or removed (41 target names before and after every run), no process was left behind, and no connection left loopback. The probe roots are removed after export.
- Hygiene: every capture was scanned for the account name, host name, home path and real-profile names. The comparator's resolved install path (account name) and the session files' `pidDomain` (host name) were redacted, as were the dummy key and the base64 launcher command; one profile term matched only inside the probe directory's own name (the capture's REDACTIONS.md). Each capture holds the run directories, the driver (`driver/`), the guard log, the batch logs and a `PROBE.md` with the agreement check and observed timings.

### Entries

1. **`--bg` launch, piped.** [bg-launch-piped](../../../fixtures/background/bg-launch-piped.json), evidence `84768e7b-f228-4a37-bd27-e5a576bb8a64`.
   - Invocation: `--bg "Say hello."`. Mode: piped. Preconditions: trusted workspace; no background service, then one already running.
   - Result: stdout `backgrounded · {short}` and four hint lines (`claude agents`, `attach {short}`, `logs {short}`, `stop {short}`), exit 0, before the Turn's first request. `{short}` is the first 8 characters of the new session UUID. The first launch in a profile adds `Starting background service…` on stderr (observed 1330.8 to 1609.6 ms; 302.8 to 426.5 ms with the service running).
   - Owner: the client starts a transient service (`claude.exe daemon run --origin transient --spawned-by {...}`) through a PowerShell `Win32_Process.Create` call, detached and outside its own tree. The service runs one worker per session: a `--bg-pty-host` process with a headless 200x50 conhost and the session process `claude.exe --session-id {S} "Say hello."`, an interactive session in auto mode that stays at its prompt after the Turn.
   - Profile: `daemon.lock`, `daemon.log`, `daemon.status.json`, `daemon/` (keys, roster, pty pids, routing), `jobs/{short}/state.json`, then `sessions/{pid}.json` (kind `bg`), the transcript, `history.jsonl` and `jobs/pins.json`.
   - Requests: a session-title request, the Turn (claude-opus-5-5, 16 tools), then a state classification of the reply (retried once when the answer is not JSON) and a "2-4 word lowercase label" request whose answer, lowercased, becomes the session's name. All carry `X-Claude-Code-Session-Id {S}` and `x-app: cli-bg`.
   - Negative paths: `--bg -p` (either order) exits 1 with "--bg and --print conflict: ..."; `CLAUDE_CODE_DISABLE_AGENT_VIEW=1` gives "'--bg' is disabled by CLAUDE_CODE_DISABLE_AGENT_VIEW."; an untrusted workspace gives "Workspace not trusted. Run `claude` in {ws2} once and accept the trust prompt, then retry." and starts nothing; `--session-id` is ignored with a warning; `--bg` without a prompt starts an idle session (`(idle — send a prompt to start)`).
2. **`agents`, piped.** [agents-list-piped](../../../fixtures/background/agents-list-piped.json), evidence `84768e7b-f228-4a37-bd27-e5a576bb8a64`.
   - Invocation: `agents`, `agents --json`, `agents --json --all`. Mode: piped. Preconditions: no session; one running (busy, then idle); one stopped; one whose session process died.
   - Result: `agents` refuses on a pipe: "'claude agents' requires an interactive terminal (output is piped or redirected) — use 'claude agents --json' for a machine-readable list.", exit 1. `--json` prints `[]` with no session, and otherwise an array sorted by `startedAt` of `{pid, id, cwd, kind "background", startedAt, sessionId, name, status, state}`: `status` `busy` during a Turn and `idle` after it, `state` `working`; `name` is the prompt until the label arrives. A stopped session is left out without `--all` and listed with `--all` without `pid` and `status`, with `state` `stopped` and the job's creation time. A session whose process died keeps `state` `working` without `pid` and `status` (the job says `crashed`, "exit 222; respawning"). A session started without a prompt is `idle`/`blocked`.
   - Negative paths: the gate ("'claude agents --json' is disabled by CLAUDE_CODE_DISABLE_AGENT_VIEW.") and an unknown option ("error: unknown option '--bogus'"), exit 1.
3. **`logs`, piped.** [logs-piped](../../../fixtures/background/logs-piped.json), evidence `84768e7b-f228-4a37-bd27-e5a576bb8a64`.
   - Invocation: `logs {short}`, `logs {prefix}`, `logs greeting` (part of the name), `logs hello` (a word of the prompt), `logs probe greeting`. Mode: piped. Preconditions: during the held Turn and after it.
   - Result: exit 0 and a VT replay of the worker's whole 200x50 screen (clear, then every row, in 24-bit color despite `NO_COLOR`): during the Turn the prompt, a spinner and the footer with "esc to interrupt"; after it the reply, the done row and the session name in the rule. A name match adds "Session {short} · c12 probe greeting" on stderr. During the Turn the name does not match yet; a word of the prompt gives "No session name matches 'hello'." with the matching task text; two words give a warning and "A name must be the only argument."
   - Negative paths: after `stop` "Couldn't read logs for {short} — session not found — it may have already ended", after the service exited "... — connect ENOENT \\.\pipe\cc-daemon-*-control", after `rm` "No session matching ...", all exit 1; a missing argument, an unknown option and the gate.
4. **`attach` at 120x40.** [attach-120x40](../../../fixtures/background/attach-120x40.json), evidence `84768e7b-f228-4a37-bd27-e5a576bb8a64`.
   - Invocation: `attach {short}`. Mode: interactive, conpty 120x40. Preconditions: the first Turn held; later the session idle.
   - Result: the session's own screen in the alternate buffer at the client's size, with the conversation so far and the live spinner. A prompt typed after attaching is a Turn of the background session (same session header, `x-app: cli-bg`). Ctrl+Z detaches silently with exit 0; the session keeps running. Closing the console during a held Turn ends the client with 0xC000013A; the session stays busy and completes the Turn unattended, and its pseudo terminal keeps the 120x40 size.
   - Negative paths: unknown id, missing argument and the gate, piped, exit 1.
5. **`stop` and `kill`.** [stop-and-kill](../../../fixtures/background/stop-and-kill.json), evidence `84768e7b-f228-4a37-bd27-e5a576bb8a64`.
   - Invocation: `stop {short}`, `kill {short}`. Mode: piped. Preconditions: an idle running session; an already stopped one.
   - Result: "stopped {short}", exit 0; the worker's process tree ends before the command returns. The job stays (`stopped`), the session file is removed and the transcript is kept. With no session left the service exits after 5 s idle. A second `stop` prints the same and starts nothing. `attach` then wakes the session ("Waking session {short}…", a new worker with `--resume {transcript}`, the whole conversation, no request), and `claude --resume` lists it as a `bg` session.
   - Negative paths: unknown id, missing argument ("Usage: claude stop <id>", also for `kill`) and the gate, exit 1.
6. **`rm`.** [rm-piped](../../../fixtures/background/rm-piped.json), evidence `84768e7b-f228-4a37-bd27-e5a576bb8a64`.
   - Invocation: `rm {short}`. Mode: piped. Preconditions: a session with a held Turn; stopped sessions; a session whose process died.
   - Result: no refusal. "removed {short}", exit 0, in every case; a running tree ends before the command returns and the held stream is closed. The job directory and routing entry are deleted; the transcript is kept; the session leaves `agents --json --all`. A dead process's session `.key` file is left behind.
   - Negative paths: `rm` again and an unknown id give "No session matching '{id}'" (without the agents hint), exit 1; the usage line with `--discard-unpushed` and `--force-remove-worktree`; the gate.

### Not covered

- `agents` on a terminal (the interactive list and its columns), its filters, and interactive sessions in the list.
- Detaching with ←, Ctrl+C or Ctrl+B d; two clients attached at once; resizing while attached; attaching by name.
- The service's automatic restart of a crashed session after 10 s, a stop that cannot be confirmed, a service that fails to start, `--add-dir` and `--exec` with `--bg`, and launcher or wrapper settings.
- Whether `--resume` lists a removed session's conversation.
- macOS and Linux.

## Comments
