# 0089. Run background Sessions under one transient service per profile

- Status: accepted
- Date: 2026-12-21
- Decided by: the implementer of ticket f12-background-and-delegated-work/16, under the owner's delegation (the spec leaves the service's names to the builder; the ownership contract is [decision D23](../specs/2026-12-18-f12-background-and-delegated-work/spec.md#decision-log))
- Kind: architecture, with identity substitution
- Deviates from reference: yes: the pipes, files and variables carry Ryuzi's name, the service is started directly as a detached process instead of through PowerShell and WMI, the lock is held by the operating system, the service writes the job on acceptance and withdraws it when its acknowledgement is not read, the failure messages are Ryuzi's own, and a job carries a seal for the conversation its Session went on to
- Spec: f12-background-and-delegated-work/R39; f12-background-and-delegated-work/R40
- Amends: none
- Amended by: none
- Superseded by: none

## Context

`--bg "<prompt>"` hands a new Session to a background service and returns at once with the Session's short id (R39). The first launch in a profile starts that service; it keeps a lock and a log in the profile, restarts crashed workers and exits after the last Session settles (R40). The reference (Claude Code 2.1.337) runs one service per configuration directory. Its Client starts it through `powershell.exe -EncodedCommand` and `Win32_Process.Create` as `claude.exe daemon run --origin transient --spawned-by {...}`, outside the Client's process tree and job. The service starts one pseudo-console host per Session, `claude.exe --bg-pty-host \\.\pipe\cc-daemon-{nonce}-pty-{short} 200 50 -- claude.exe --session-id {S} "<prompt>"`, which owns a headless conhost and the Session's process (`bg-launch-piped.json`, `expected.processes`). Its pipe names come from a 16-digit nonce in `daemon/pipe.key` (`chunk-he6aan4z.js`, `O`). The spec leaves to the builder how Ryuzi's service names its processes, pipes and profile files.

The root spec requires one writer per Session: a detach succeeds only after the service owns the Session, and a second writer is refused. Tickets 63 (the pseudo-console host), 64 (worker restart) and 17 (list, stop and idle exit) build on this record.

## Decision

**Publication hold, 2026-12-21.** Only a build with the engine's `testing` feature recognizes these three new invocations. The published executable keeps the earlier `ryuzi: unsupported invocation` response to `--bg` and starts no process. The controlled worker cannot run a Turn until ticket 63, and the service has no stop or idle exit until ticket 17. Ticket 17 removes the hold after both are available. Cargo enables the feature for the CLI integration tests through their development dependency.

### Roles of the one executable

Ryuzi stays one executable ([ADR 0074](0074-keep-one-executable-in-layers-with-dependencies-pointing-inward.md)) with four roles in a background Session:

- The Client: `ryuzi --bg [prompt]`. It checks the launch, makes sure the service runs, sends the launch request and prints the block once the service acknowledges it.
- The service, or supervisor: `ryuzi daemon run --origin transient --spawned-by {"label":"ryuzi --bg","cwd":"<Workspace>","pid":<Client pid>}`. The Client starts it with the Client's environment, in the home folder, as a detached process with no console and no window. Its standard streams are null, and no handle of the Client is inherited. It breaks away from the Client's job when the job allows that. It owns no terminal.
- The worker: `ryuzi --bg-pty-host \\.\pipe\ryuzi-daemon-<nonce>-pty-<short> 200 50 -- <ryuzi> --session-id <S> [prompt]`. The service starts one worker per Session in the Session's Workspace, without a window. The worker owns the Session's terminal. Ticket 63 makes it host the Session's process in a 200x50 pseudo-console. Until then it is a controlled worker. It registers with the service and holds the Session without running a Turn, and it ends when the service closes its standard input, so a worker never outlives its service.
- The Session process: `ryuzi --session-id <S> [prompt]` under the worker (ticket 63). It is the only writer of the Session's journal.

### Files in the profile

The profile is the folder that holds the user settings, `RYUZI_CONFIG_DIR` or `.ryuzi` in the home folder ([ADR 0004](0004-own-profile-and-environment-namespace.md)). Its background files are:

| File | Writer | Content |
|---|---|---|
| `daemon.lock` | the service | `pid`, `version`, `jsonPath`, `logPath`, `startedAt`, `origin`, `spawnedBy` and `procStartFt`, the service's start time as Windows reports it |
| `daemon.log` | the service | one line per event, such as `bg dispatched <short>` |
| `daemon.status.json` | the service | `supervisorPid`, `supervisorProcStart`, `writtenAt` and `workers` |
| `daemon/pipe.key` | the first process that needs it | the 16 lowercase hexadecimal digits of the pipe nonce |
| `daemon/control.key` | the first process that needs it | the 32 hexadecimal digits every control request must carry |
| `daemon/roster.json` | the service | `workers.<short>`: one registration per worker process |
| `daemon/pty-pids/<short>.pid` | the service | the worker's process id |
| `jobs/<short>/state.json` | see "One writer" | the durable job |
| `sessions/<pid>.json` | the Session process (ticket 63) | the Session process's registration |

The two keys are written once, through a staged file that is published only when no key exists yet. The reference's `daemon/dispatch/` file path, `daemon/gateway-routed/`, `jobs/<short>/tmp/` and the provider environment it keeps in the roster are not part of this layout.

### Discovery, the lock and a stale lock

The Client and service check the owner of the open lock file against the Windows user. A service restricts the lock to that user before publishing its identity. A Client requires a live process with the recorded `pid` and `procStartFt` and a ping reply from that process. On each connection, including dispatch, the Client checks the pipe server's Windows process id and the recorded start time before sending the control key.

The service holds `daemon.lock` open for writing for its whole life. Other processes may only read it, so a second service cannot open it, logs `service <pid> found daemon.lock held by another service; exiting` and exits with status 0. The operating system releases the file when its holder ends, however it ends. A lock whose process is gone or started at another time is stale: the Client starts a new service, which takes the file over and writes its own record. Two Clients that find no service both start one. One takes the lock, the other ends, and both Clients send their launches to the one that holds it. A Client whose own service exited with status 0 keeps waiting for the winner. A Client whose service exited with another status, or that hears no answer within 30 seconds, fails.

### Pipes

Each pipe name is `\\.\pipe\ryuzi-daemon-<nonce>-<role>`. The nonce comes from `daemon/pipe.key`, so the pipes belong to one profile, and a service or Client of another profile never reaches them. The roles are:

- `control`: the service's control pipe.
- `pty-<short>`: the worker's terminal pipe (ticket 63).
- `rv-<short>`: the Session's message pipe (tickets 63 and 71).

**Amendment, 2026-12-22.** Ticket 71 follows the reference source (`chunk-nve6b5rm.js`, `ghc`) and recording (`bg-launch-piped.json`, `expected.profile.roster` and `session`). The roster uses `rv-<short>` for rendezvous. Each Session process serves a separate inbox for local peers at `\\.\pipe\LOCAL\ryuzi-msg-<32 hex>` by default or at the local pipe named by `--messaging-socket-path`.

The service creates the control pipe as its first instance, which fails when another process already owns the name. Each instance grants access only to the Windows user running the service and refuses remote clients. The worker pipes must do the same. Each request carries the control key. The service refuses a wrong key, rechecks trust in the requested Workspace and accepts only an empty options list until a later ticket implements options.

### The launch request and its acknowledgement

A request is one JSON line, and so is its answer. The Client sends:

```json
{"proto":1,"op":"dispatch","auth":"<control key>","d":{"proto":1,"short":"<short>","sessionId":"<S>","cwd":"<Workspace>","prompt":"<prompt or null>","options":[],"createdAt":<ms>,"source":"shell"}}
```

`short` is the first 8 characters of the new random Session id `<S>`. The Client makes a new id for every launch and ignores `--session-id` with the recorded warning. `options` holds the Session options the Session starts with, in order. `--bg` passes none yet. The service answers `{"ok":true,"op":"dispatch","short":...,"sessionId":...,"pid":<worker pid>}` or `{"ok":false,"code":...,"error":...}`. A ping is `{"proto":1,"op":"ping","auth":...}`, answered with `{"ok":true,"op":"ping","pid":...,"version":...}`.

The service creates `jobs/<short>/`, which fails when that id is taken. It starts the worker and waits up to 5 seconds for the worker to confirm its pid and the Session arguments it received. It writes the job, pid file, roster and status before logging `bg dispatched <short>` and answering. The Client checks the operation, both ids and the worker pid. Ownership passes when the Client reads the answer. If registration fails or the Client leaves before reading, the service ends the worker and removes the job, roster entry and pid file.

The Client waits up to 6 seconds for the answer. It prints `backgrounded · <short>` and the four hints only after an acknowledgement. Without one, it gives the cause in Ryuzi's words, exits with status 1 and prints nothing on stdout. The Session stays with the caller, and no worker or job is left for it. The checks that refuse a launch before anything starts are, in this order: the `--bg` and `--print` conflict, then the Workspace's trust. Both are in the recording's words.

- Amendment 2026-12-23 (f12-background-and-delegated-work/21). With the agent view off, by `RYUZI_DISABLE_AGENT_VIEW` or `disableAgentView`, a launch is refused before both of these checks, so it starts no service and leaves no job ([bg-disabled-piped.json](../../tests/fixtures/background/bg-disabled-piped.json)).

### One writer

- Amendment 2026-12-22 (f12-background-and-delegated-work/18). The control operations `attach` and `wake` open a Session's screen and resume a stopped Session from its journal. Their request and reply lines are defined in `crates/ryuzi-engine/src/adapters/output/daemon/client.rs` and `windows.rs` in the same folder. After the `attach` reply, `terminal.rs` defines the input, resize, output, replacement and end frames on that connection.
- The Session's journal has exactly one writer, the Session process under the worker. The Client never opens it, and the service never writes it. An attached Client (ticket 18) replaces the earlier attached Client as the one that drives the Session's screen. Journal ownership does not move to it ([decision D23](../specs/2026-12-18-f12-background-and-delegated-work/spec.md#decision-log)).
- The job is written by one process at a time. The service writes it at acceptance, after a worker ends (tickets 64 and 17) and once a restarted Session has registered (ticket 64). The Session's worker writes it while it runs (ticket 63).
- Amendment 2026-12-22 (f12-background-and-delegated-work/40). This replaces the empty options restriction and adds a startup write to the job. `--bg` passes the Session options `-w`, `--worktree [name]` and `--permission-mode <mode>` as given, and the service accepts an options list of those alone. The Session's process starts with `--session-id <S>`, the options and the prompt, with `--` before a prompt that follows a `-w` without a name ([bg-worktree-permission.json](../../tests/fixtures/background/bg-worktree-permission.json), `expected.launch.sessionProcess`). The Session's process, under its worker, makes the worktree and writes its path and branch to the job once, as `worktreePath` and `worktreeBranch`, before its first Turn. The job's `cwd` stays the Workspace (`expected.launch.job`). Its registration's `cwd` is the worktree, and its `status` is `waiting`, with `waitingFor` `permission prompt`, while a permission prompt is open (`expected.waitingOnPermission`). Detaching leaves the prompt open for the next Client.
- Amendment 2026-12-22 (f12-background-and-delegated-work/65). The control operation `screen` answers with what draws a Session's screen, and `logs` prints it. The service keeps each Session's screen, read from its console's output by `grid.rs` beside `windows.rs`, not the raw output the reference keeps and filters (`chunk-dmyq58fg.js` `pushRing`, `chunk-06334fgv.js` `_t`): Ryuzi's shell writes only the cells that change, so a tail of its output loses rows. The screen belongs to the Session's worker entry, so a crashed Session keeps it, with the notices, while its replacement is due (ticket 64), and a Session that ends or is given up loses it. A background Session draws in true colours. A Client attached in a terminal that takes no colours (`NO_COLOR`) leaves them out of what it writes, where the reference's Client sends its colour level and the Session draws at it (`chunk-yw9syv6a.js` `colorLevel`, `chunk-gsedmfsp.js` `clampForAttacher`).

- Amendment 2026-12-22 (f12-background-and-delegated-work/66). With `--bg --resume <value> [prompt]` the Client does not always make a new id. When the conversation the value names can go on, the request's `sessionId` and `short` are the conversation's and `d.resume` is `{"from": <value>, "fork": false}`. A conversation that runs, that another process holds, whose short id's job cannot take it, or that is named by less than its whole id is copied instead: a new id with `{"from": <value>, "fork": true}`. `--fork-session` beside `--resume` asks for that copy, and nothing is decided or noted. The Client decides from the live registrations, the short id's job, the workers and the journal's lock (`chunk-06334fgv.js` `Cn`, [bg-resume.json](../../tests/fixtures/background/bg-resume.json)); the service still gives one job no second worker. The Session's process starts with `--resume <id>` and the prompt after `--`, or with `--session-id <new> --fork-session --resume <value>` and the prompt. A conversation that goes on in an earlier job takes that job again, in its folder, which the Client and the service trust anew in place of the Client's own folder, with its creation time; a dispatch that fails puts the job back as it was. A job whose Session never had a Turn has no journal: its Session starts anew with `--session-id <id>` and the prompt, or else the job's `intent` (`chunk-jf5bp8cv.js` `Aqi`). A job folder without a record is no job. One such dispatch runs at a time, and none while a Client wakes a Session; the launch of a new Session waits for neither. Before its shell opens, such a Session registers with no status while it waits at the session picker, and as `waiting` while it waits at the history-transfer question.

- Amendment 2026-12-23 (f12-background-and-delegated-work/23). This replaces amendment 40's "once". A background Session's process also writes `worktreePath` and `worktreeBranch` when EnterWorktree or ExitWorktree moves it: the worktree it made and works in, or none ([bg-isolation-piped.json](../../tests/fixtures/background/bg-isolation-piped.json), `jobIdle`), and its registration's `cwd` follows the folder it works in. `rm` is the Client's: it has the service end the job's worker, and without a service takes only a settled job no worker holds as ended. Then, with no registration of the job left, it removes the worktree the job names and its branch under its own checks, and the job folder, so the job's last write is its removal.
- Amendment 2026-12-23 (f12-background-and-delegated-work/20). A shell hands its own Session over with `/background`: a dispatch with `source` `slash`, `d.resume` `{"from": <the shell's Session>, "fork": true}`, `d.handed` with the job's `intent` and last reply, and as `options` the shell's launch options, its Model, its permission mode and, when a Turn was left unanswered, `--reply-on-resume`. The service takes any option words from such a request. The Session's process reads them as a shell launch and refuses one it could not have been launched with. The job keeps them as `respawnFlags`, without `--reply-on-resume`, with `interactiveLineage`, and a woken or continued Session takes them again. As for `--bg`, the Session's process starts once the shell has exited, so it forks a journal no process writes any more. Two further requests come from a Session's own shell: `{"op":"leave","short":...}` sends the attached Client to the agent view, with a frame of its own, and `{"op":"kill","short":...,"from":"session"}` is `/stop`, which leaves the job's `detail` `stopped from session` ([slash-background-120x40.json](../../tests/fixtures/background/slash-background-120x40.json), [slash-stop-120x40.json](../../tests/fixtures/background/slash-stop-120x40.json)).

- Amendment 2026-12-23 (f12-background-and-delegated-work/19). The control operation `{"op":"respawn","short":...}` starts a Session again under its id, for `respawn <id>` and `respawn --all` ([respawn-piped.json](../../tests/fixtures/background/respawn-piped.json), `chunk-jf5bp8cv.js` `Aqi`). The service checks the saved Session id, the Workspace's trust and, by the live registrations and the journal's lock, that no other process has the conversation open. Only then does it end the running process, wait until it is gone and start the next one, which resumes the journal without a prompt, or starts anew when there is none. The answer is `{"ok":true,"op":"respawn","short":...,"pid":...}`, or a refusal whose code is `EKILL` when the end could not be confirmed. The service writes the job once the new worker is registered and before its Session's process may run. A `--bg --permission-mode <mode>` job keeps the option as `respawnFlags`, so a respawned, woken or continued Session takes it again.

- Amendment 2026-12-23 (f12-background-and-delegated-work/21). After each Turn the Session's process writes to its job where the job stands and what to call it, as the Provider that answered the Turn says ([ADR 0007](0007-no-model-request-before-a-submitted-prompt.md)). It also writes that a restarted Session is at its prompt again, which the service wrote before (ticket 64). So the service writes the job only while no process of the Session runs: before it lets one run and after it has ended. A restart leaves the job of a Session that is done, has failed or waits for its user as it is. Giving the Session up leaves only one that is done, unless its Workspace is no longer trusted (`chunk-ff125bag.js` `ct`).
- Amendment 2026-12-25 (f12-background-and-delegated-work/75). Which conversation a job names, and who may change it. `sessionId` is the Session the job was launched for. It never changes, and the short id is its start. `resumeSessionId` is the conversation that a wake, `respawn` and a crash restart open. Only the Session's own process changes it: at once when `/clear` begins a conversation, and at the end of the first Turn in a conversation that `/resume` opened. `/resume` alone leaves it ([background-wake-120x40.json](../../tests/fixtures/background/background-wake-120x40.json), `expected.conversation`). The one exception is `--bg --resume <sessionId>`: the service then names the Session's own conversation again, before it lets the process run. Beside the id the process writes `resumeSeal`, an HMAC-SHA256 of both ids under `daemon/control.key`, and the service refuses a job whose two ids differ without that seal. So a job that something else edited, or that came from another profile, opens no conversation its Session was not in. A program of the same Windows user that reads the key is not kept out. The reference has no such mark. The process starts with the job's short id in `RYUZI_BACKGROUND_JOB` and `--resume <resumeSessionId>`, so the two may differ. A wake makes the checks of a respawn, the one for another process that has the conversation open included, and starts in the worktree the job names while its folder exists. Each change of the permission mode in the Session replaces the `--permission-mode` in the job's `respawnFlags`, which the next start takes. In the amendment of ticket 64 below, this replaces that a restart resumes the launch's Session id and always takes the launch's mode.

### Job state and registration

- The job, `jobs/<short>/state.json`, is durable and outlives the service. It holds the id (`short`, `daemonShort`), the Session (`sessionId`, `resumeSessionId`), `cwd`, the times (`createdAt`, `updatedAt`), `name`, `intent`, `template` `bg`, `backend` `daemon`, `state` (`working` at acceptance), `detail` (`starting…`, or `(idle — send a prompt to start)` without a prompt) and `tempo` (`active`, or `blocked` without a prompt).
- A registration names one running process and ends with it. The service registers each worker in `daemon/roster.json` with `pid`, `procStart`, `sessionId`, `ptySock`, `cliVersion`, `startedAt`, `attempt` (1, and one more per restart), `cwd` and `dispatch`. The Session arguments the worker confirmed go in `dispatch.launch.args`. The Session process registers itself in `sessions/<pid>.json` with its `pid`, `sessionId`, `cwd`, `startedAt`, `kind` `bg`, `jobId`, `name` and `status` (`busy` or `idle`), per ticket 63.

### Cold start, restart and exit

- `RYUZI_DAEMON_COLD_START`, when it is `transient` or `ask`, comes before the `daemonColdStart` setting of the local, project and user settings files, and the default is transient (`chunk-5kmbjrwz.js` `Psi`). The reference offers to install a persistent service for `ask` only behind its `tengu_amber_anchor` flag, which is off by default (`chunk-1wrt1neb.js` `$t`). Ryuzi has no installer, so `ask` starts a transient service.
- A crashed worker is restarted from its journal; see the amendment below.
- Listing, `stop` and the service's exit 5 seconds after the last Session settles, with its lock, status and pid files removed, belong to ticket 17. Until then the service runs until it is ended from outside.
- The service is built for Windows. On other platforms `--bg` refuses with Ryuzi's message until a later ticket builds a socket transport.

**Amendment 2026-12-22 (f12-background-and-delegated-work/64): restart of a crashed worker.** The rules follow `chunk-dmyq58fg.js` (`onExit`, `scheduleRespawn`, `gt`) and [agents-list-piped.json](../../tests/fixtures/background/agents-list-piped.json), `expected.afterRestart`.

- A worker that ends with a status other than 0 without a stop has crashed. The worker takes the low byte of its Session process's status, never 0 for a failure, and ends with a failure when its console host is lost. A status of 0 ends the Session without a restart.
- The service keeps the Session's job, roster entry and screen, waits 10 seconds and starts another worker under the same Session id. The job reads `crashed` with `exit <n>; respawning`, then `resuming`, then `running` once the new Session process is idle. A job that waits for its first prompt keeps its record. The roster's `attempt` counts up.
- The new Session process starts with `--resume <S>` and the launch's `--permission-mode`, or the `respawnFlags` a handed-over Session's job keeps, or as it was launched when no journal was written yet. A `-w` Session runs again in the worktree its job names under `.ryuzi\worktrees`. The service checks the Workspace's trust again.
- A background Session's shell always uses the fullscreen renderer (`chunk-2h7h8xbz.js` `gm`, `bg_forced_on`). It keeps no boot entry, so a worker that crashes or is stopped soon after its start is not counted as a failed start of that renderer. The screen-reader mode, when it is on, still draws its lines on the main screen, where the reference chooses fullscreen for a background Session before it looks at that mode (not measured).
- The screen shows `session crashed (exit <n>)` and that the Session restarts in 10 seconds. An attached Client stays through the restart, and what it types meanwhile is lost. A Client that attaches while no screen is drawn yet is told after half a second that the Session is starting (`chunk-1wrt1neb.js`).
- A stop during the wait cancels the restart. The wait also ends with the service.
- The Session is given up, its job `failed` with the reason, when a worker ends before its Session registered (except a first worker that printed nothing, which is replaced once), when three in a row end within 5 seconds of their start, and at the twentieth attempt. A worker that ran for 300 seconds starts the count again. A replacement that does not start is an attempt too, and another follows. A Workspace that is gone or no longer trusted, or a program that is no longer where the service was started from, ends the restart at once.
- A copy that wrote no journal starts again from the conversation it was launched with. When that value names no journal, as a partial id or a title does, the Session is given up once the wait is over, with `source session <value> not found` (`doSpawn`). Leaving the picker of `--bg --resume <partial id>` ends the Session's process with status 1 (`chunk-bskk86gb.js` `Mo`), so it is a crash that ends this way, and no second picker opens (not measured).
- A Session registers under its job's name, else the prompt of the launch that started it, else its job's first task or its short id. The roster keeps that prompt as `dispatch.seed.intent`, so a restarted Session keeps its name (`chunk-06334fgv.js` `bn`, `chunk-dmyq58fg.js` `ve`). The first task is Ryuzi's stand-in until ticket 21 labels a job: the reference names a Session without a name or a prompt by its short id.
- The reason of a worker that ended before its Session registered ends with the last 200 characters it printed, with secrets masked, also the end of a key that the environment key's question shows ([ADR 0010](0010-credentials-rejected-prompts-headless-consent-and-journal.md)). A Client that was attached leaves with the reason, and `attach` refuses a Session that was given up, with the reason, instead of waking it (`chunk-06334fgv.js`). One given up because its Workspace was not trusted is woken as before, and the service checks the trust again.
- Ryuzi takes the Session's registration as the sign that a worker is ready, where the reference waits for its rendezvous connection. It resumes the launch's Session id, also after `/clear` or `/resume` switched the conversation in the Session, and it does not continue an interrupted Turn ([F06 R32](../specs/2026-12-18-f06-sessions-and-history/spec.md)).

## Options not chosen

- Start the service through PowerShell and WMI as the reference does. A direct detached start leaves the service outside the Client's console and streams. A job that allows breakaway is left as well. It runs no second interpreter.
- Let the Client write the job before dispatching it, as the reference does, and remove it on failure. With the service as the only writer at acceptance, a refused or unread launch leaves nothing to clean.
- A lock file created exclusively and recovered by deleting it. Two services can both judge it stale and delete each other's lock. A file the operating system holds for its owner has no such race.
- One service for the machine. A Client of one profile could then reach the Sessions and keys of another.

## Consequences

- Each profile, including each test's temporary profile, has its own service, pipes and keys, so tests can run at the same time. A test ends the service and workers its profile records, by process id and start time, until ticket 17 provides `stop`.
- R39 stays partial until ticket 63 runs the Session's Turn in the worker. R40 stays partial until tickets 63, 64 and 17 land. The persistent installation for `ask` and other platforms also remain partial.
- The tests are in `apps/cli/tests/background.rs`.

## Evidence

- [bg-launch-piped.json](../../tests/fixtures/background/bg-launch-piped.json): `expected.launches`, `expected.processes`, `expected.profile` (`afterClient` and `roster`), `expected.shortId`, `expected.streams` and `negativePaths` 0, 2, 3 and 4.
- [agents-list-piped.json](../../tests/fixtures/background/agents-list-piped.json): `expected.afterRestart`. A restarted worker re-registers about 10 seconds after the crash with attempt 2, while the job keeps its id (ticket 64).
- [stop-and-kill.json](../../tests/fixtures/background/stop-and-kill.json): `expected.stop.service`. The service exits 5 seconds after the last Session settled and removes its lock, status and pid files (ticket 17).
- `chunk-he6aan4z.js`: `pipe.key`, its 16-digit nonce and `O`, which names every pipe `\\.\pipe\cc-daemon-<nonce>-<role>`, by static reading.
- The worker schema `De` and roster field list `vt` in `chunk-fhsb242g.js` place the arguments under `dispatch.launch.args` and omit a separate `command` member.
- `chunk-06334fgv.js`: the launch block (`pJt`, `padEnd(26)`), the conflict and `--session-id` messages and the order of the checks, by static reading.
- `chunk-5kmbjrwz.js` `Psi` and `chunk-1wrt1neb.js` `$t`: the cold-start order and the flag that gates the installation offer, by static reading.
