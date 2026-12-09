# C03: Characterize Command and mention discovery

ID: C03

Status: ready-for-agent

Milestone: M0

Families: F03

Seams: S2

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: 284630449fd9c4086bc951845389045381d7f1d5 for entries 1–8 below; b25784c69e886e37d4a3b49ce76369fe17f9032c for entries 9–16; 3dbc9eaa57ea36e1749c273746d1bb39b54a0ba9 for entries 17–25; ca04280312e0e9f245c0473e0000f9f914b0beb1 for entries 26–32; 219958a52c8e7c2fbb5ae152d305de3462b49396 for entries 33–39; 9c4db3c8622ab4c308591b19f98aa1d935fd07ad for entries 40–47, entry 46 without Enter on `/heapdump`. Signed-in mode, Enter on `/heapdump` and later modes: pending.

Blocked by: none for the measured entries; [D0](../../../plans/README.md) is Approved. The remaining unchecked item is blocked by an authorized real account (signed-in mode); its Windows Terminal part moved to [P50](64-close-the-release-scope-against-evidence.md). See that item.

## Measurement

Discover a command, an alias and a workspace mention; dismiss one and invoke another.

- [x] Reconcile visible choices with descriptors by mode, capability and registry revision, including computed or contributed names. Done for one mode: interactive, fullscreen, API key profile with no account, built-in commands and bundled skills only, on Windows. See [slash-menu-120x40](../../../fixtures/discovery/slash-menu-120x40.json) `registerReconciliation`.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.
- [x] Reconcile the menu and the @ list with user, project and plugin commands, skills, agents and an MCP server, and in the classic renderer. Record what a submitted @ file mention sends, in a git repository and outside one. See entries 9-16.
- [x] Restate the session files in every launch file list as timed effects, with their timing from the composer's first frame ([ADR 0015](../../../docs/adr/0015-compare-persistent-files-not-transient-ones.md)). Define `{pid}`, `{hash}` and `{timestamp}`, and name `proxyEvents` consistently. State the key form behind the small-model requests. Measure the menu and the @ list at 80x24, and what a submitted directory, line range, path with spaces, outside file, agent or MCP resource mention sends. See entries 17-23, and entries 24 and 25 for the corrections that followed the wave 4 verification.
- [x] Measure the @ list and a submitted mention in git repositories with commits, from a repository subfolder and in a linked worktree; the classic renderer at 80x24; ignored, binary, large and empty files and a directory in a mention; and, observed only under ADR 0015, the session-file status of other submissions, of panels and of `/clear`. See entries 26-32.
- [x] Before P04 clears them, find whether the agent and resource rows depend on the run directory. Also:
  - state the warm-up's marketplace precondition, with and without concurrent load;
  - measure the @ list in git and the classic renderer's panels and submissions at 80x24;
  - measure menu and @-list keys without a fixture;
  - measure contributed command clashes, invalid front matter, profile subfolders and a description column past 32;
  - measure the menu and the @ list at 70x24, 60x20 and 40x20.

  See entries 33-39.
- [ ] Reconcile the menu in the remaining modes: signed in to an account, and in Windows Terminal itself. Blocked:
  - Signed in to an account: no authorized account is available. The probe discipline allows no real credentials and no network beyond loopback. In the pinned build, the account profile comes from the OAuth service (`/api/oauth/profile` on `https://api.anthropic.com`, or one of three listed non-loopback hosts that `CLAUDE_CODE_CUSTOM_OAUTH_URL` accepts), not from `ANTHROPIC_BASE_URL` (static reading). The loopback mock therefore cannot supply it. Answering for that service at the loopback proxy would measure invented account replies, not the signed-in mode.
  - Windows Terminal itself: moved to [P50](64-close-the-release-scope-against-evidence.md) on 2026-12-07; until then conhost is the comparison terminal, an accepted harness limitation ([ADR 0001](../../../docs/adr/0001-parity-contract.md)). [conpty-capture](../../../tools/conpty-capture/README.md) can launch only the inbox conhost. Its README records that the conhost bundled with Windows Terminal could not be launched because access was denied. No harness drives a Windows Terminal window.
- [x] Queued by [P04](19-discover-and-dismiss-a-command-or-mention.md) in wave 7 and carried over at its integration on 2026-12-08. P04's records rely on these comparator observations, which no fixture recorded; ticket 19's comments list them with their cases. See entries 40-47; Enter on `/heapdump` is blocked (entry 46):
  - the window filling from above, the column held at two fifths of the width plus 4, the label cut from its start, and the classic list's size on small screens (`86d3c667-25d8-4a77-8be6-a7c8105f2cb4`);
  - Esc on the no-match row in both renderers; the selection rule for filters that do not lead their first match, with Up, Down, Tab and Enter from no selection; no menu after a second '/'; the near-miss suggestion and the 'Args from unknown skill' entry; history.jsonl skipping a repeat within a session; the fullscreen transcript under an open list and when it overflows;
  - the argument hints and aliases of the built-in commands (`53c4d5d6-7b7c-4025-890e-19ceada82ab2`, hints120), and the registry tie order, including /diff under '/to';
  - Tab writing the alias an entry shows, a name in other capitals submitted with the menu closed, notices and the no-match row wider than the screen in both renderers, the fixed argument rows after a completed name, and the hidden built-ins' rows and what each does on Enter, which [ADR 0038](../../../docs/adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md) (D35) keeps (`72a1d676-6f4f-438c-959e-441df441dbe5`, `d857c358-632c-476b-b7df-53086169d931`).
- [x] Queued by [P04](19-discover-and-dismiss-a-command-or-mention.md) and [P03](18-edit-a-draft-and-leave-the-terminal-clean.md) in wave 8 and carried over at its integration on 2026-12-09 (wave 8 report, finding 10). Their records rely on these comparator observations or list them as unverified, and no fixture records them; tickets 19 and 18 give the cases. See entries 48-54. One case is blocked: the Args row for a command marked sensitive, since no command of the pinned build is marked sensitive (entry 49):
  - the open @ list's word rule: the list going on after an '@' that follows a path ('@src\app\@READ', '@src@READ') and closing after a bare '@'; a bare word after a space or after punctuation, typed in one write while the list is open; the same texts pasted; and a write that the console delivers in more than one read (`c248d0ad-740f-4286-9035-b8d30907ff42` atopen2120, `d5aed8e5-42e0-4808-a8f3-b8009c55515b`, `ce804774-6b60-4c80-8277-94b3ffea864b` atword120);
  - the '∷ Args from /<typed>: <args>' row under each refusal of a never-listed command, for a hidden exact-name command typed with arguments, with secret-like arguments, and for a command marked sensitive;
  - the history line of a typed command with spaces inside and at the ends, for /tui, /login, /logout and /model, and after Tab completion;
  - a command's and an agent's description when the front matter nests 'description:' under another key or indents a top-level key;
  - the scrolled transcript's top row at several offsets and sizes, for one-row notices and for entries of several rows;
  - a command description with wide or emoji text: P03's `wrap::words` now wraps by grapheme cells, while `menu.rs` cuts by characters;
  - the mention-keys fixtures' notes say a folder suggestion is inserted with no space after it, but their drawn cursor shows one space (column 11 for '@alpine\', column 8 for '@src\').

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- The comparator is the pinned build. Its hash was checked before the first probe and after the last.
- The host is conpty-capture from C02 on the inbox Windows pseudo console (conhost), at 120x40, with `WT_SESSION` set. It is not Windows Terminal.
  - Keys are sent as win32-input-mode records, and typed text is sent in one write.
- Each run uses a new profile directory, home, app data, `TEMP` and workspace. All of them lie in one directory per run, under a probe root outside the account's home directory.
  - Before each batch, no directory between the probe root and the drive root held a `.claude` directory, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git`.
- The environment is built from scratch:
  - minimal `PATH` without git (entry 6 adds git);
  - `NO_COLOR=1`;
  - telemetry, nonessential traffic and the autoupdater off.
- A dummy key is supplied, and the base URL points at the [loopback mock](../../../tools/mock-provider/README.md), which replies `ok` and logs every request.
- A loopback responder on the mandated proxy address answers the two startup reachability checks and refuses everything else, as in C02.
- Launch 1 of every run completes onboarding (theme, key approval, security notes) and trusts the workspace. The measured steps are relaunches into that profile and workspace.
  - During launch 1, the responder refused `downloads.claude.ai`. In entry 6, it also refused `github.com`. No measured relaunch opened a proxy connection.
- What each run left behind:
  - Profile: `.claude.json`, `settings.json`, one or two `.claude.json` backups and an empty `sessions/`, plus the following:
    - `history.jsonl`, when something was submitted or cleared;
    - `projects/<workspace key>/<session>.jsonl`, when a command or prompt left a transcript record;
    - `projects/<workspace key>/memory/` (empty), from the first prompt sent to the model, in entries 3 and 4;
    - `projects/<workspace key>/<session>/custom-title.json`, from `/rename <name>`, in entry 4;
    - `plugins/marketplaces/` (empty), in entry 6.
  - Home: the empty `AppData/Local` and `AppData/Roaming` that the probe script creates.
  - Temporary directory: one empty `claude` directory.
  - Workspace: no changes.
- Two runs of every entry were compared step by step on these values:
  - visible rows, after the listed placeholders are substituted;
  - inverse cells;
  - screen buffer and exit status;
  - file changes;
  - mock requests.

  Every entry agreed in both runs. The comparison left out the effects that depend on elapsed time, which were measured on their own (see [Timed effects](#timed-effects)).
- Run labels: every entry cites `run-<case>-1` and `run-<case>-2` of its evidence ID.
  - In run 1, the first input of each measured launch came about 1.4 s after the composer was first seen. In run 2, it came about 12.4 s after, once the timed effects had expired.
  - These runs replace the earlier evidence named in each fixture's `coverage`. That evidence kept the profile, home and temporary directories under the account's home directory, outside the probe discipline. The account name has been redacted from it.

### Probe conditions for entries 9-16

Entries 9-16 share the conditions above, with these differences:

- The probe wrote every contribution inside the run directory before launch 1: profile commands, skills and agents; workspace `.claude/commands`, `.claude/skills` and `.claude/agents`; a plugin marketplace directory; and the MCP server script with the workspace `.mcp.json`. Each fixture lists these files with their text under `contributions`.
  - Entry 14 lists the `.mcp.json` and the server script `mcp/server.js`. In the `.mcp.json`, placeholders replace the run directory and the path of the node executable.
  - Entries 15 and 16 have no contributions, so their `contributions` is empty.
- When a typed query replaced the previous draft, the driver first deleted that draft with Backspace. The fixtures mark such a query with `afterDraft: ""`.
  - Other text was typed into the draft that the previous step left, which is empty at the start of a launch. In this way, `src` in entry 15 and `please` in entry 16 extend the draft.
  - Each fixture defines the step input fields it uses in its `normalizations`.
- Entry 12 installs the plugin between launch 1 and launch 2 with two piped commands, `plugin marketplace add <dir>` and `plugin install probe-plugin@probe-market`, in the same environment.
- Git is on `PATH` only in the git case of entry 16. There the probe ran `git init` and `git add -A` in the workspace, with a run-local home. Nothing was committed, and the workspace itself is the repository root.
- In run 1, the first input of each measured launch came about 1.0 s after the composer was first seen. In run 2, it came about 12 s after.
- During launch 1, the responder refused `downloads.claude.ai` in every run.
  - In the git case of entry 16, it also refused `github.com`. That was an attempt to clone the official plugin marketplace. It left a temporary `plugins/marketplaces/<name>..~<tag>/.git` skeleton and a lock file in the profile, and removed both before exit.
  - No measured relaunch opened a proxy connection. No request reached the mock without a submitted prompt.
- What the runs left behind, beyond the list above:
  - entry 11: a transcript from running `/skills`;
  - entries 10 and 16: `history.jsonl`, a transcript and an empty `memory/` from the submission;
  - entry 12: `settings.json` gains `extraKnownMarketplaces` and `enabledPlugins`, and the profile gains `plugins/known_marketplaces.json`, `plugins/installed_plugins.json`, a copy of the plugin under `plugins/cache/probe-market/probe-plugin/0.0.1/` and an empty `plugins/marketplaces/`;
  - entry 14, approved or rejected: `.claude/settings.local.json` in the workspace, and `.config/git/ignore` in the home holding `**/.claude/settings.local.json`;
  - entry 14, approved: MCP client logs under `AppData/Local/claude-cli-nodejs/Cache/<workspace key>/mcp-logs-probe/` in the home, and an empty `claude/<hash>/<session>/started` file per launch in the temporary directory;
  - entry 15: `settings.json` gains `tui: "default"`, and `/tui classic` leaves a transcript.
- The run directory's `mcp/` folder holds the probe server's script and the log it writes of the messages it receives and the replies it sends. Changes there come from the probe server, so entry 14's file lists leave them out. Its `serverMethods` are read from that log.
- Two runs of every entry agreed step by step on the values listed above, after the normalizations in each fixture. The fixture generator checked every listed row against the same step of both runs. For menus, it also checked the window rule at every position.
  - The only differences were the time each process ended and the session ID in the exit screen's resume hint. These are timing and identity values that are not compared.

### Probe conditions for entries 17-23

Entries 17-23 share the conditions for entries 9-16, with these differences:

- Entries 20 and 21 run at 80x24 from the first launch on. The others run at 120x40.
- Every run supplied a dummy key beginning `sk-ant-api03-` in `ANTHROPIC_API_KEY`. The mock logged it as `x-api-key`, with no `Authorization` header. `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_SMALL_FAST_MODEL` and `ANTHROPIC_DEFAULT_HAIKU_MODEL` were unset.
- In entry 17, a probe watcher polled the profile's top level, `sessions/` and `backups/` about once a millisecond. It logged each change with its wall-clock time, the file's modification time and the content of `sessions/*.json` and `.claude.json`. The harness posted to the watcher before its first step, which puts harness time on the watcher's clock.
  - The composer's first frame is the end of the first output chunk after which the screen showed the footer.
- In run 1, the first input of each measured launch came about 1.4 s after the composer was first seen (1.8 s in entry 17). In run 2, it came about 12.4 s after (12.8 s in entry 17).
- Workspaces:
  - entries 17 and 20: empty, not a git repository;
  - entries 21 and 22: the files of entry 16 outside git; entry 22 adds `my notes.txt` in the workspace and `outside.txt` in the run directory, one level above it;
  - entry 23: `README.md`, the agent `.claude/agents/probe-agent.md` and a `.mcp.json` naming a stdio probe server `probe` that offers two text resources and nothing else. Launch 1 approved the server (Up ×2 and Enter on "Use this MCP server").
- Entries 22 and 23 submit each mention in its own relaunch, so each has a fresh session.
- During launch 1, the responder refused `downloads.claude.ai` in every run. No measured relaunch opened a proxy connection, so every `proxyEvents` is empty.
- What the runs left behind, beyond the base list:
  - entry 20: `history.jsonl`, from Esc Esc clearing `/he`;
  - entries 22 and 23: `history.jsonl`, transcripts and an empty `memory/`;
  - entry 23: the files of entry 14, approved.
- Two runs of every entry agreed step by step on the values listed above, after the normalizations in each fixture. The fixture generator checked every listed row against the same step of both runs, and stopped at any difference. It checked the mock requests, file changes and proxy events the same way. For the 80x24 menu, the window rule was checked at every position.
  - The only differences were the completion line's verb and clock, the session ID, the MCP log's file name, and the step at which that log first appeared.

### Probe conditions for entries 24 and 25

Entries 24 and 25, and the corrections to entries 16, 17, 21 and 22, rest on evidence `5efc55bc-0612-4c5c-bad2-d1797bc287fc`. Its conditions are those of entries 17-23, with these differences:

- The watcher of entry 17 ran in every launch, and also polled the temporary directory's `claude/` tree three levels deep.
- The composer's first frame is the arrival of the output chunk that carries the first footer `auto mode on`. In the classic renderer, cursor sequences separate its words.
- Cases, two runs each: the steps of entries 21 and 22 and of entry 16 outside git and in git; onboarding, `/tui classic`, then a classic relaunch with `/rename probe-name`; onboarding with the MCP server dialog approved, and rejected, each followed by an idle relaunch.
- Tie order: in one run at each size, onboarding and then 12 relaunches at 80x24 and 12 at 120x40 of the workspace of entry 16 outside git. Each ran `@src` (`look at @src` at 120x40), Down ×2, Tab, Esc, then `@app`, Down ×3, Tab, and quit.
- The comparator executable ran 300 times as its embedded ripgrep (argv0 `rg`, `--no-config`), with the arguments of the @ file index outside git (static reading), on the same workspace.
- In all, 64 processes were watched: 16 first launches, 44 fullscreen relaunches, 2 classic relaunches and the 2 processes that `/tui classic` started.
- The checker compared the eight full runs with the corrected fixtures, row by row, with the mock requests, file changes and proxy events. All agreed.

### Probe conditions for entries 26-32

Entries 26-32 rest on evidence `c3ff8ec3-55f6-42c6-908e-29faab9a00b8`. Their conditions are those of entries 17-23, with these differences:

- Seeded onboarding: before launch 1 the probe wrote the profile's `.claude.json` (onboarding completed for 2.1.337, the dummy key's last 20 characters approved, and `hasTrustDialogAccepted` for the folders each fixture names) and `settings.json` (`theme: "auto"`, and `tui: "default"` in entry 29). No onboarding screen or trust dialog was shown.
- Launch 1 of every run is a warm-up: the composer, 8 s idle, then Ctrl+C twice. In it the comparator tried to install the official plugin marketplace. A refusing logger on the proxy port answered 403 to `CONNECT downloads.claude.ai:443`, and also to `CONNECT github.com:443` when git was on `PATH`. The comparator recorded the attempt in `.claude.json` with a retry time. No measured launch (launch 2 and later) opened a proxy connection, so every `proxyEvents` is empty.
- The proxy port held only that refusing logger, not the reachability responder of C02.
- Git for Windows' `cmd` directory was on `PATH` in entries 26-28 and the git case of entry 30. The probe made each repository with `GIT_CONFIG_NOSYSTEM=1`, a run-local home and fixed dates. It set `user.name` `Probe User` and a `user.email` in the repository's own config, except in the uncommitted control of entry 26 (`git init` and `git add -A` only).
- The watcher of entries 24 and 25 ran in every launch: the profile's top level, `sessions/` and `backups/`, and the temporary directory's `claude/` tree, about once a millisecond.
- Both runs of a case used the same timing: the first input came 1.83-1.86 s after the composer's first frame in entries 26-30, and 2.93-2.95 s after it in entries 31 and 32 (watcher clock, all measured launches). The timed effects of the [Timed effects](#timed-effects) section were therefore present in both runs; the fixtures leave them out as before.
- What the runs left behind (names and sizes in the evidence's `leftovers/`):
  - Profile: `.claude.json`, `settings.json`, one or two `.claude.json` backups and an empty `sessions/`. With git on `PATH` (12 of the 20 runs), also an empty `plugins/marketplaces/`. Where something was submitted (entries 28, 30, 31 and 32): `history.jsonl`, one transcript per session under `projects/<workspace key>/` that recorded a command or prompt (1 in entry 28, 5 per run in entry 30, 3 in entry 31, 3 in entry 32), and an empty `memory/`.
  - Home: the empty `AppData/Local` and `AppData/Roaming` that the probe creates. Temporary directory: an empty `claude/`.
  - Workspace: unchanged; the repositories keep the `.git` the probe's git commands made.
- Two runs of every case agreed step by step on every listed row, selection, drawn cursor, window position, file change, mock request and proxy event, after the normalizations in each fixture. The fixture generator checked each value against both runs and stopped at any difference. In entries 31 and 32 it also checked the order and fields of every session-file change; the times are given as the observed minimum and maximum.
  - The only differences were the completion line's verb and clock, session IDs, process IDs, the derived session name's two hexadecimal digits, and the times. Both runs drew the tied @ matches of entries 29 and 30 in the same order.

### Probe conditions for entries 33-39

Evidence for these entries:

- entry 33: `17180a8e-1c4a-4563-89ec-f5dec817ec99`;
- entries 34 and 35: `43c5b924-c44d-453c-b6a5-bc19eee4b0ef`;
- entries 36-38: `3278d8a6-d4ff-4ca5-8a4d-d602692c543d`;
- entry 39: `886615d9-242a-4738-98b3-9cc071c25ed0`.

The conditions are those of entries 26-32, with these differences:

- The refusing logger listened on the node's assigned proxy port, 127.0.0.1:19110.
- The measured launches' empty `proxyEvents` hold only because launch 1 recorded the marketplace attempt before its Ctrl+C (entry 34). Every fixture that uses the warm-up now says so in its warm-up condition.
- Where git was on `PATH` (entry 34 and the git case of entry 35), `GIT_SSH_COMMAND` named a stub that logged its arguments in the run directory and exited 255. Git's SSH transport therefore opened no connection.
- A load monitor ran in every launch. It sampled CPU use every 0.5 s and counted the pseudo-console harness processes every second. Other probe nodes ran on the machine at the same time: 2-8 such processes.
- The first input came 1.8-1.9 s after the composer's first frame in every measured launch (watcher clock).
- The terminal size was set from launch 1 on: 120x40, 80x24, 70x24, 60x20 or 40x20, as each entry says.
- What the runs left behind is listed in each evidence's `leftovers/`. Beyond entries 26-32's list:
  - an empty `plugins/marketplaces/` where git was on `PATH`;
  - the contributed profile files of entries 33 and 38.
- Two runs of every case agreed on every listed row, selection, drawn cursor, hint, file change, mock request and proxy event, after each fixture's normalizations. Entry 33's forms B and C are the exception: rows recorded per form are not compared across forms. The fixture writers checked every value against both runs and stopped at any difference.
  - Classic launch 3 of entry 35 differed only in the order in which the mock received each submission's naming request and turn. The fixture compares those requests in a canonical order and lists each run's order.

### Probe conditions for the wave 7 correction round

The independent verification `19920cd3-86f3-469e-bf16-31519860ba15` of `8ad1c74` rejected six fixtures. The cases it rejected were measured again under the conditions of entries 33-39, with these differences:

- Evidence:
  - entries 36 and 37 at both sizes, and entry 38 at 80x24: `58b2db97-a7b8-4563-a674-0e0b96ce9fe3` (`k120-1`, `k120-2`, `k80-1`, `k80-2`, `c80-1`, `c80-2`);
  - entry 34's short case: `6f5815a0-889b-4893-b896-d60a936e710e` (`mk-<repository>-late-<n>` and `mk-<repository>-early-<n>`).
- The run directories lay in a new label folder of the same probe root. The driver is wave 7's, with two changes:
  - every draft clear of the keys runs is End, then Backspace;
  - the `late` and `early` launch 1 variants of entry 34.
- The fixture writers of wave 7, changed only in the wording and in listing the exit write at 80x24, checked every value against both new runs and stopped at any difference. Run on the wave 7 runs of `3278d8a6-…`, the same writers gave the same fixtures, apart from the evidence fields and the coverage.

### Probe conditions for the wave 7 second correction round

The independent verification `eb2327ce-f2be-4349-8404-4464032e13d3` of `2032e8c` rejected two fixtures. Their exit steps listed `.claude.json`'s exit write but not the session transcript's write after the Ctrl+C. The two cases were measured again under the conditions of the first correction round, with these differences:

- Evidence: entries 37 and 38 at 80x24, `48cf3cee-9df3-475a-a62b-b6adf3b0b202` (`k80-1`, `k80-2`, `c80-1`, `c80-2`).
- The run directories lay in another new label folder of the same probe root. The driver's cases are unchanged.
- The fixture writers now read each exit step's list from the runs: every change the file lists keep, from the Ctrl+C on. They checked it and every other value against both new runs and stopped at any difference. Run on the 80x24 runs of `58b2db97-…` and of `3278d8a6-…`, they give the same lists.

### Probe conditions for entries 40-47

These entries measure P04's queue (the last Measurement item). Evidence:

- entries 40 and 47: `a0920dbf-753d-4c1a-88e9-9ffa6f41bf00`;
- entries 41, 42 and 43: `cc10048e-9c91-40ed-97b7-9f74f472ee06`;
- entries 44, 45 and 46: `1ca81cb8-f3e9-4886-a334-a3dd9ed7ddf8`.

The conditions are those of entries 33-39, with these differences:

- The run directories lay in a new label folder of the same probe root, checked before each batch for `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` and `.git` up to the drive root (the driver checks again before every launch).
- The refusing logger listened on the node's assigned proxy port, 127.0.0.1:19150. No other port in 19000-19999 was bound; the mock and the watcher took ports the system chose.
- git was never on `PATH`. Every launch still set the git egress guard: `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0` and `GIT_SSH_COMMAND` naming a stub that logs its arguments in the run directory and exits 255. No run directory held a stub log.
- The driver is wave 7's with new cases. In `a0920dbf-…` each draft clear is Backspace presses after a draft whose cursor is at its end; from `cc10048e-…` on it is End, then Backspace presses, because Up and Down on a no-match row move the composer's cursor. `driver/check_empty.py` confirmed the composer empty after every clear in both runs.
- Fixtures from `cc10048e-…` on give the whole screen once (`startRows`) and then, for each reading, only the rows that changed (`rowsChanged`); each step also gives the draft and the selected entry read from its rows. A classic status row is listed without the effort notice at its right end (a timed effect), and the date in a request's system message is `{date}`.
- Fixture rows use the placeholders of entries 33-39, and `{productName[0:k]}…` and `{workspace[0:n]}…` for the product name and the launch folder cut with `…` (as in `fixtures/terminal/classic-header-path.json`). Every occurrence of the assistant's name in a description is `{assistantName}`, and `Anthropic` is kept as shown.
- From `1ca81cb8-…` on, a bundled skill's argument hint is `{bundledSkillArgumentHint '/<skill>'}` and its argument rows are `{bundledSkillArgumentRow '/<skill>' k}`, as its description already was; a skill label that shows an alias (`/doctor (checkup)`) keeps it. A reading label used twice in a launch gets `.2` in the fixture.
- In `1ca81cb8-…`, the tie walks (`tiew-1`, `tiew-2`) ran as a second run list right after the first, once `ties-1` showed which classic lists are longer than 19 entries. `/heapdump` was typed but never run: its dump-folder search can reach folders outside the profile and the probe root on this machine.

### Probe conditions for the wave 8 correction round

The independent verification `c4253ed0-221d-446d-9ced-51bc61844dc9` of `8e3d6a7` rejected the two fixtures of entry 40 on wording: the first loop of their `windowModel` text did not add the rows kept above the selection to B. Entry 40 was measured again in `c2f96453-4693-4139-b164-752fab9c2dde` (`win120-1`, `win120-2`, `win80-1`, `win80-2`) under the conditions of entries 40-47, with these differences:

- The run directories lay in another new label folder of the same probe root, checked before the batch (the driver checks again before every launch).
- The refusing logger listened on this node's assigned proxy port, 127.0.0.1:19151.
- The driver is the copy kept in `a0920dbf-…`, with only the label folder and the port retargeted. Its fixture writer differs only in the corrected `windowModel` text and in naming `a0920dbf-…` as `earlierEvidence`.

### Probe conditions for entries 48-54

These entries measure the wave 8 queue (the last checked Measurement item). Evidence:

- entry 54: `9aed815f-5ed5-434b-a323-8bcdd12e8ad0`;
- entry 48: `ac096a73-6694-4201-9f0d-61322a767875`;
- entries 49 and 50: `21896b3a-2dcf-431a-bb65-71238cf83f11`;
- entries 51 and 53: `b185daf8-22d1-4e10-8edc-468b3fb983dd`;
- entry 52: `d2d39ff4-65c4-42a2-877a-6f87ef33b91a`.

The conditions are those of entries 40-47, with these differences:

- The run directories lay in a new label folder of the same probe root. Before each batch the folders up to the drive root were checked for `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` and `.git`, and the driver checks again before every launch.
- The refusing logger listened on this node's assigned proxy port, 127.0.0.1:19120. No other port in 19000-19999 was bound; the mock and the watcher took ports the system chose.
- git was on `PATH` only in the git cases (`foldg120-*`, `foldg80-*` and `wordg-*`). There the probe made a repository with two commits, as for entry 26. Every launch set the git egress guard, and no run directory held a stub log.
- The driver is wave 8's with new cases. Each draft clear is End, then Backspace presses. `driver/check_empty.py` confirmed the composer empty after each of the 60 clears in `9aed815f-…`, 152 in `ac096a73-…` and 54 in `b185daf8-…`. The cases of `21896b3a-…` and `d2d39ff4-…` submit every line and clear nothing.
- Steps can also paste: the text is sent in one write between `ESC [200~` and `ESC [201~`. They can also send a text as several writes a set time apart, or one write per character.
- Every fixture gives the whole screen once (`startRows`) and then, for each reading, only the rows that changed.
- From `21896b3a-…` on, every row uses the identity placeholders (`{productName}`, `{assistantName}`, `{activeModelLabel}`), not only the menu rows.
- The secret-like arguments of entry 49 were invented for the probe. They appear in fixtures as `{fakeAnthropicKey}`, `{fakeGithubToken}`, `{fakeAwsKeyId}` and `Bearer {fakeBearerValue}`, and their text stays in the evidence.
- In `21896b3a-…`, each `/logout` launch exits the comparator. The probe copied `.claude.json` and `settings.json` before such a launch and wrote them back after it. `history.jsonl` was not restored.
- Entry 51's @ rows with an absolute path show `{runDir}`. They hold for this evidence's run directories only; entry 33 showed that such rows depend on the run directory's path.
- Entry 52's fixtures add `topRow`, computed by `driver/toprow.py` in the evidence and equal in both runs. `topRow` rebuilds the whole transcript from the readings after each submit. For each reading it then gives the scroll offset, what the whole transcript holds at the screen's row 0, and every row the screen shows differently.

### Timed effects

Evidence `09b62de4-c66a-4917-8174-ffe4f648ad99`, recorded as `timedEffects` in [slash-menu-120x40](../../../fixtures/discovery/slash-menu-120x40.json). Two runs agreed. Times are counted from the first frame that showed the composer.

- Row 35 shows the effort notice for about 10 s, while no menu row or other notice covers it.
  - Before then, closing the menu shows it again. Submitting an unknown command does not end it.
  - A command panel ends it early. After `/help` or `/usage` opened and closed before 10 s, row 35 stayed blank.
  - After the notice expires, the row stays blank.
- "esc again to clear" takes row 35 from the effort notice. If the notice has not expired, it then returns for about 10 s more.
- The footer suffix ` · ← for agents` shows only while the draft is empty, and only for about 10 s. Closing a command panel before then leaves the draft empty, so the suffix shows again.
- About 10 s in, `.claude.json` is written to drop the process from `fullscreenBootPending`. A process that exits sooner does this in its exit write.
- A `.claude.json` write adds a backup only when the newest backup is at least 60 s old. At most five are kept.

Fixtures therefore list row 35 only when a menu row or a notice holds it, and they show the footer without the suffix. File lists leave out the boot write, backups, and the lock and temporary files of a `.claude.json` write. [ADR 0015](../../../docs/adr/0015-compare-persistent-files-not-transient-ones.md) (D13) settles what is compared: the state after exit and the files a user sees as product data, not the transient session and probe files or the timing of writes.

Session files, evidence `3790c10e-7fdf-4a25-aa05-f410118b389d`, recorded as `sessionFiles` in [slash-menu-120x40](../../../fixtures/discovery/slash-menu-120x40.json) (entry 17). Two runs agreed to within 6 ms.

- In its two relaunches `sessions/{pid}.{hash}.key` was written about 190 ms before the first frame, and `sessions/{pid}.json` about 120 ms before it. `sessions/{pid}.json` was rewritten about 25 ms after the first frame (status idle). It is rewritten again when the status, the name or the session ID changes. Both are removed at exit.
- Re-measured in 64 processes (`5efc55bc-…`, see the conditions for entries 24 and 25). Each range below is the smallest and largest value seen there, not a bound. What these lines claim is the order of the events.
  - Fullscreen relaunch: the key file came 127-230 ms before the first frame. `sessions/{pid}.json` was created without a status 95-145 ms before it and rewritten with `idle` 19-54 ms after it.
  - First launch: the same shape. The key file came before the first screen, 50-63 ms before the theme picker's first frame.
  - Classic renderer: the composer is drawn first. `sessions/{pid}.json` was created 36-38 ms after the frame and rewritten with `idle` 60-62 ms after it.
  - A prompt with a file mention, `/rename` or `/tui classic` set `busy` 35-65 ms after its Enter, and `idle` came again when the command or turn ended (`/tui classic` restarts the process instead). Other kinds of submission were not timed.
- Every process also added the file-watch probe `claude/fswatch-probe-{hex12}/probe` in the temporary directory 79-137 ms after the first frame, and removed it 393-512 ms after, within the first second.
- Entries 31 and 32 (`c3ff8ec3-…`) timed with the watcher the rewrites that had been read from step snapshots: `waiting` and `idle` around `/help` and `/model`, the new session ID on `/clear`, and `busy` and `idle` around a plain prompt, a project command and an agent mention. Their ranges are in those entries and fixtures.
- The independent verification of `54a402e` timed 50 more processes. Several of its values fell outside these ranges, by up to about 40 ms: `busy` came 98.5-104.7 ms after the Enter of an agent-mention or project-command submission and 30.7 ms after `/clear`'s, and the probe was kept up to 376.5 ms. Every order held. So in the fixtures these times appear only in `sessionFiles`, as observed ranges, and the normalizations describe the order.
- Every fixture says in a normalization that the session files and the probe are observed but not compared. A session-file change is listed under `timedFiles`, apart from `files`. esc-in-filtered-menu lists none, as none of its listed steps changed a session file. Fixtures with launch-level lists also list the probe under `timedTemp`.
- At 80x24 the effort notice and "esc again to clear" sit on row 19, padded so that they end at cell 77 (entry 20).

### Fixture text

- Built-in commands and the four built-in prompt commands in the register (`/init`, `/insights`, `/statusline`, `/team-onboarding`) are recorded as shown, with the ADR 0001 identity substitution.
- The descriptions of bundled skills and workflows and of built-in agents are not copied. They appear as `{bundledSkillDescription '/name'}` and `{agentRow 'name'}`, and the raw text stays in the evidence.
- If Ryuzi is to show its own text in those rows, that text is a product decision, not a measurement.
- Entries 9-16 also use the following placeholders:
  - `{profileDir}`, `{runDir}` and `{workspace}` stand for run paths.
  - In recorded requests, `{titleInstruction}`, `{attributionReminder}`, `{environmentBlock}`, `{gitStatusReminder}`, `{readCallReminder}` and `{readResultReminder}` stand for comparator prompt text. That text is not copied. Only its position is recorded, together with the measured fields named inside the braces.
  - Probe-written contributions (commands, skills, agents, the plugin and the MCP server's prompts and resources) are recorded as written. Their directories follow [ADR 0004](../../../docs/adr/0004-own-profile-and-environment-namespace.md) (profile layout) and [ADR 0005](../../../docs/adr/0005-project-settings-under-ryuzi-directory.md) (project settings location).
- Entries 17-23 add these placeholders:
  - `{pid}`, `{hash}` and `{timestamp}` (in a backup name) are defined in `sessionFiles.placeholders` of slash-menu-120x40. `{logTimestamp}` is an MCP log's UTC start time, and `{tempKey}` the 16 hexadecimal digits of the temporary directory's `claude/<key>/`. mcp-prompts-and-resources-120x40 keeps `{timestamp}` and `{hash}` for these two and now defines them there.
  - `{padTo78}` pads a row with spaces to 78 cells. In a bundled skill's description, `line k` marks the k-th row of a wrapped one, and `cut` a row that ends with `…`.
  - `{bashCallReminder}` and `{bashResultReminder}` stand for the Bash form of the Read reminders. `{agentMentionReminder: 'name'}` stands for the sentence asking the model to invoke the named agent, and `{resourceContentsReminder: "text"}` for the framing of a resource's text. None of that text is copied.
- Entries 24 and 25 add these placeholders:
  - `{tiedFile 1}` and `{tiedFile 2}` stand for two @ matches that tie, in the order the list draws them.
  - `{hex12}` stands for the 12 hexadecimal digits in the name of the file-watch probe's directory.
- Entries 26-32 add these placeholders, each defined in the normalizations of the fixture that uses it:
  - `{emptyFileWarning}` stands for the comparator's warning, inside a Read result, that the file is empty. `{tooLargeMentionNote: path, size}` stands for its note that a mentioned file was too large to attach, with the measured path and size. `{localCommandCaveat}` stands for its caveat, before a local command's record in a request, that the command ran locally. None of that text is copied.
  - `ws-{hex2}` is the derived session name in `sessions/{pid}.json`: `ws-` and two hexadecimal digits.
  - `{runDirFwd}` is `{runDir}` with forward slashes, as the profile's `projects` keys are written.
  - `{gitStatusReminder: {...}}` gives the measured fields as a JSON object: `branch`, `mainBranch`, `gitUser`, `status` and `recentCommits`. Entry 16's fixture names only the branch and the status, in its own form.

### Entries

1. **Command menu, 120x40.** [slash-menu-120x40](../../../fixtures/discovery/slash-menu-120x40.json), evidence `34f864a2-c888-4c5a-b121-d48e4f88e72d`.
   - Invocation: `/` in an empty composer.
   - Observed: a five-row window above the composer, the first entry selected and marked only by `❯` under `NO_COLOR`. Descriptions start at column 32, which is 4, plus the longest name, plus 3.
   - Observed: 79 entries. First come 58 built-in commands in ASCII order, then 21 prompt commands (bundled skills and workflows). Up and Down wrap around.
   - Observed: the window keeps the selection on its middle row. Long descriptions wrap at a word boundary, and an entry is never shown cut in part.
   - Observed: Esc closes the menu and keeps `/`. A second Esc arms "esc again to clear". Row 35 follows the [timed effects](#timed-effects).
   - Observed: nothing is written to history or a transcript, and no request is made.
   - Reconciliation: 55 of the register's 94 literal names are visible and 39 are hidden in this mode. 24 visible names are not in the register.
2. **Filtering, Tab versus Enter, and help.** [filter-and-help](../../../fixtures/discovery/filter-and-help.json), evidence `a475890d-ad6b-4d24-8bcb-c71bcbbffd06`.
   - Invocation: `/he`, then Down ×10, Backspace ×3, then `/he` with Tab and Enter, then the Right arrow and Esc in the help panel, then `/he` with Enter.
   - Observed: ten matches in a fixed order, /help first. They use the same window and description column, and the list wraps.
   - Observed: Tab completes `/help ` and shows the argument hint `[command]`; nothing runs. Enter runs the selected command at once, whatever part of its name was typed.
   - Observed: /help opens a panel with the tabs General, Commands and Custom commands.
     - The Commands tab lists all 79 commands in one alphabetical list. Descriptions there are cut with `…` instead of wrapping.
     - Esc closes the panel and leaves the composer empty and focused.
     - Running /help writes one history line and no transcript record.
   - Negative path: deleting the whole draft closes the menu, and nothing runs.
3. **Aliases.** [aliases](../../../fixtures/discovery/aliases.json), evidence `44ecd0ea-14f1-4e48-9865-03836e00143b`.
   - Invocation: `/new`, `/rese` and `/clear` selected with Enter; `/reset` and `/quit` typed with the menu closed; `/qui` selected; `/exit` typed.
   - Observed: a match by alias shows as `/clear (new)`, `/clear (reset)` or `/exit (quit)`. A match by name has no annotation.
   - Observed: every path runs the canonical command. The transcript and the next request record `/clear`; history records the alias as typed or matched.
   - Observed: /clear replaces the transcript with `❯ /clear` and starts a new session with its own transcript file. The next request carries only the new prompt.
   - Observed: the first prompt also creates an empty `projects/<workspace key>/memory/` directory.
   - Observed: /quit and /exit exit 0. After a conversation, the main screen keeps a two-line resume hint.
   - Observed: launch 2 made one session-naming request with the small model, before the second prompt's turn. Both runs did so.
   - Negative path: not exercised for aliases beyond this list.
4. **Commands with arguments.** [argument-commands](../../../fixtures/discovery/argument-commands.json), evidence `86f802c9-9a81-417e-9660-0d78558dba2a`.
   - Invocation: `/ren` with Tab, then a typed name; `/rename second-name` typed in full; `/col` with Tab, then a choice selected and inserted with Tab; `/color red` typed in full.
   - Observed: Tab shows `[name]`, or every choice of `/color`, as a hint one cell after the cursor.
     - For `/color` the choices are also listed in the menu rows, without a selection. They wrap around and use the same window.
     - Tab inserts the chosen value without a trailing space.
   - Observed: results are recorded as `⎿` rows ("Session renamed to: …", "Session color reset to default", "Session color set to: red"). The session name appears at the right end of the composer's top rule.
   - Observed: `/rename <name>` also writes `custom-title.json`, holding the name, `by: user` and a time, in a directory named after the session. A second rename rewrites it.
   - Observed: the draft is empty afterwards. No command makes a request.
   - Negative path, without a conversation:
     - Bare `/rename` prints "Couldn't generate a name: no conversation yet. Usage: /rename <name>".
     - `/color mauve` is refused with the list of choices.
5. **Esc in a filtered menu.** [esc-in-filtered-menu](../../../fixtures/discovery/esc-in-filtered-menu.json), evidence `a8461d81-44a8-4bb1-b952-433fc2747ce5`.
   - Invocation: `/he`, Left, then Esc presses spaced 1.5 s apart, or 150 ms apart (two or three presses).
   - Observed: the first Esc closes the menu only. It keeps the draft and the cursor position, even one moved with Left, and the composer keeps focus.
   - Observed: the next Esc arms "esc again to clear" for the double-press window. A third Esc within the window clears the draft and writes it to `history.jsonl`.
   - Observed: typing after the first Esc inserts at the kept cursor and reopens the menu.
   - Negative path: two quick presses leave the draft intact, with the hint showing.
6. **@ mention.** [file-mention](../../../fixtures/discovery/file-mention.json), evidence `d4940acf-7396-4b11-9b3a-5c1d20c9c0c3`.
   - Preconditions: the workspace is a git repository with nested files and one file named in `.gitignore`. Git is on `PATH`.
   - Invocation: `look at @`, Down ×9, Esc; queries `sec`, `secret.log`, `main` with Tab, `gu` with Esc, `src` with Enter on a directory, and `READ` with Enter. In a second relaunch: `look at @` with Down ×16, then `se` with Down ×6.
   - Observed: a bare `@` lists the top level as read from disk, `.git\` and the ignored file included, then the built-in agents as `* name (agent)` rows. Nothing is selected until Down is pressed.
   - Observed: with a query, only tracked paths match, case-insensitively, with forward slashes inside. Directories end with `\`. Files are listed before agents.
   - Observed: six agents follow the files: claude, claude-code-guide, Explore, general-purpose, Plan and statusline-setup. The description column is 6, plus the longest label in the current list, plus 3. That is 34 for a bare `@` and 33 for `@se`.
   - Observed: Tab replaces the query with the only match, adds no space and leaves the list open. Enter inserts the path and one space and closes the list. A directory is not opened.
   - Observed: Esc closes the list and keeps the typed text.
   - Negative path: the ignored file is never offered for a query, not even its full name. There is no "no match" row. No request is made.
7. **Unknown command and a lone `/`.** [unknown-command](../../../fixtures/discovery/unknown-command.json), evidence `e356c57d-2b42-4002-b5ee-45205f02627f`.
   - Invocation: `/nosuchcommand` with Enter; `/` with Esc, then Enter; `/` with Enter while the menu is open.
   - Observed: `No commands match "/nosuchcommand"` replaces the menu. Enter adds the system notice `∷ Unknown command: /nosuchcommand` and an informational transcript record. No user turn starts, and no request is made.
   - Observed: a lone `/` with the menu closed adds the user row `❯ Commands are in the form /command [args]`, and no model turn starts.
     - Contrary to the expected zero requests, this made one session-naming request to the mock in both runs.
   - Observed: Enter with the menu open runs the first entry, `/add-dir`, and opens its dialog. Esc cancels it with "Did not add a working directory."
8. **Disabled and unavailable commands.** [unavailable-commands](../../../fixtures/discovery/unavailable-commands.json), evidence `aa66389b-d319-46f2-8880-15f9b9d5e7a1`.
   - Invocation: `--disable-slash-commands`, then `/`, `/help` and `/usage`. Without the flag: `/usage`, `/upgrade` and `/extra-usage` in a profile with an API key and no account.
   - Observed: with the flag, no menu opens. Every name, built-in or not, gets the no-match row and `∷ Unknown command: /…`.
   - Observed: without an account, `/usage` is listed and opens the settings panel's Usage tab, which shows only this session's figures.
   - Observed: `/upgrade` is hidden. Typed in full, it is refused with "/upgrade needs a Claude subscription. This session uses ANTHROPIC_API_KEY instead." `/extra-usage` is hidden and unknown.
   - Observed: no request is made.
9. **User commands.** [user-commands-120x40](../../../fixtures/discovery/user-commands-120x40.json), evidence `8b5c9d57-2d59-41f2-8dc3-4e394bfd075a`.
   - Preconditions: three files in the profile's `commands/`: one sorts first, one has an argument hint, and one has no front matter. A fourth file, with a 30-character name, is added before launch 3.
   - Invocation: `/`, Up, Down, Down ×83, Esc; `/dep` with Tab; `/zz`; `/help` with Right ×2 and Esc. In launch 3: `/`, Up, Esc, Backspace, `/probe-c`.
   - Observed: `<name>.md` is offered as `/<name>`. The description is the `description` front-matter value, or otherwise the first body line, followed by ` (user)`.
   - Observed: 82 entries. The user group comes between the 58 built-in commands and the 21 prompt commands, sorted by name. Up on the first entry still wraps to `/workflow-authoring`.
   - Observed: Tab on `/dep` completes `/deploy ` and shows `[environment] [--dry-run]` one cell after the cursor.
   - Observed: the description column is 4, plus the longest name among all commands, plus 3. User commands count: it is 32 with three short names and 38 with the 31-cell name, built-in rows included. The window rule held at all 84 positions checked: the open menu and after each press.
   - Observed: help's Custom commands tab lists the user commands alphabetically with the same suffix, at its own column (4 + longest + 3). The Commands tab still lists 79 entries, without them.
   - Negative path: none beyond Esc. No request was made.
10. **Project commands and a name clash.** [project-commands-120x40](../../../fixtures/discovery/project-commands-120x40.json), evidence `02f67bad-1b22-4321-b679-1d8331f38407`.
    - Preconditions: the trusted workspace's `.claude/commands/` holds `build.md` (no front matter), `review-pr.md`, `frontend/component.md` and `frontend/forms/field.md`. The profile holds `review-pr.md` and `deploy.md`.
    - Invocation: `/` with Down ×86; `/rev`, `/front` and `/frontend:f` with Tab; `/build`; `/help` with Right ×2 and Esc. In launch 3: `/review-pr 42`, Esc, Enter.
    - Observed: the groups run built-in, then user (`/deploy`, `/review-pr`), then project (`/build`, `/frontend:component`, `/frontend:forms:field`), then the prompt commands. The suffix is ` (project)`.
    - Observed: subdirectories are joined with `:`. Tab shows `<name>` for `/frontend:component`. The window rule held at all 87 positions checked.
    - Observed: the clash keeps the user copy. Only it is listed, completed (with no hint, since it has none), shown in help and run. The project copy is not offered anywhere.
    - Observed: submitting `/review-pr 42` sends two requests.
      - First, a session-naming request with the small model. Its `<session>` holds the typed line and the user copy's description.
      - Then the turn. Its user message holds the attribution reminder, a block `<command-message>review-pr</command-message>`, `<command-name>/review-pr</command-name>`, `<command-args>42</command-args>`, and the user copy's body with `$ARGUMENTS` replaced by `42`.
      - A trailing message with role `system` holds the environment block.
    - Observed: help's Custom commands tab lists user and project commands together, alphabetically, each with its suffix. The Commands tab still lists 79 entries, without them.
    - Negative path: a nested command without a hint completes with no hint.
11. **User and project skills.** [skills-120x40](../../../fixtures/discovery/skills-120x40.json), evidence `b12d1b09-ee5d-48e4-b712-4204e76322fd`.
    - Preconditions: the profile holds `skills/probe-user-skill/SKILL.md` and `skills/hidden-user-skill/SKILL.md`, which has `user-invocable: false`. The workspace's `.claude/skills/` holds `probe-project-skill`, with the hint `[topic]`, and `nodesc-skill`, which has no description.
    - Invocation: `/` with Down ×84; `/probe` and `/probe-p` with Tab; `/hidden` with Esc; `/nodesc`; `/skills` with Enter and Esc.
    - Observed: skills join the groups of their source: `/probe-user-skill … (user)` after the built-in commands, then `/nodesc-skill` and `/probe-project-skill … (project)`. That makes 82 entries. A missing description falls back to the first body line. Tab shows the hint. The window rule held at all 85 positions checked.
    - Observed: `/skills` lists all four skills, the hidden one included, each with its source and a token estimate. Running it leaves a transcript.
    - Negative path: `/hidden` gives `No commands match "/hidden"`, and Esc leaves that row and the draft unchanged.
12. **Plugin commands, skill and agent.** [plugin-contributions-120x40](../../../fixtures/discovery/plugin-contributions-120x40.json), evidence `1644e8e7-3273-44ee-9250-2fefd8fb31c9`.
    - Preconditions: a run-local marketplace directory with one plugin. It has a command with the hint `[name]`, a skill and an agent. It is installed offline with the two CLI commands (see the conditions for entries 9-16).
    - Invocation: the two CLI commands; then `/` with Down ×83, `/probe`, `/hello` with Tab, `@` with Down ×14, Esc, `@plugin`.
    - Observed: the CLI prints `Adding marketplace…✔ Successfully added marketplace: probe-market (declared in user settings)` and `Installing plugin "probe-plugin@probe-market"...✔ Successfully installed plugin: probe-plugin@probe-market (scope: user)`. Both exit 0 with empty stderr and make no network request. The profile effects are listed in the conditions.
    - Observed: `/probe-plugin:hello` and `/probe-plugin:plugin-skill` are listed as `(probe-plugin) <description>`. They are sorted by name among the bundled prompt commands, after the built-in commands. The column is 33, and the window rule held at all 84 positions checked.
    - Observed: Tab on `/hello` completes `/probe-plugin:hello ` with the hint `[name]`.
    - Observed: the @ list adds `* probe-plugin:plugin-agent (agent)` among the agents, and the agent column grows to 42.
    - Negative path: none exercised (no disable or uninstall).
13. **User and project agents in @ mentions.** [agent-mentions-120x40](../../../fixtures/discovery/agent-mentions-120x40.json), evidence `91518c7d-678a-43a5-acd4-135f1afb0c7b`.
    - Preconditions: the profile holds four agents: one with a long name and description, `shared-agent` (user copy), and `no-description-agent` without a description. The workspace holds `probe-project-agent` and `shared-agent` (project copy).
    - Invocation: `@` with Down ×16, Esc; `@shared`; `@agent` with Down ×3 and Enter; `@no-desc`.
    - Observed: four files, then ten agents in case-insensitive order. The 15th press wraps.
    - Observed: the agent column is 6, plus the longest label, plus 3, which is 52 here. Descriptions are cut to 60 cells with `…`.
    - Observed: for `shared-agent` the project copy wins, which is the opposite of commands.
    - Observed: Enter on an agent inserts `@"shared-agent (agent)"` and a space.
    - Observed: with a query, the file results include the absolute paths of the agent files the comparator loaded, from the profile and from the workspace.
    - Negative path: the agent without a description is not an agent. It is offered only as a file, since its front matter needs both `name` and `description`.
14. **A local stdio MCP server, approved and rejected.** [mcp-prompts-and-resources-120x40](../../../fixtures/discovery/mcp-prompts-and-resources-120x40.json), evidence `6dfbbe38-290f-4392-a41f-aa71ec94ab1a`.
    - Preconditions: the workspace `.mcp.json` declares a server `probe`, a probe script run by node from the run directory. It offers two prompts and two resources, no resource templates and no tools.
    - Invocation: launch 1 follows the trust dialog. Approved: Up ×2 and Enter on "Use this MCP server". Rejected: Enter on the focused default. Approved launch 2: `/` with Down ×83; `/probe`; `/summ` with Tab; `@` with Down ×15; `@probe` with Down and Tab; `@archive` with Down and Enter. Rejected launch 2: `/probe`, `@probe`, `@` with Down ×13.
    - Observed: the dialog "New MCP server found in this project: probe" offers three choices. The third, "Continue without using this MCP server", is focused.
      - Approval writes `{"enabledMcpjsonServers": ["probe"]}` to `.claude/settings.local.json`. Rejection writes `disabledMcpjsonServers`.
      - Both add `**/.claude/settings.local.json` to the home's `.config/git/ignore`.
    - Observed, approved: `/probe:greet (MCP)` and `/probe:summarize-notes (MCP)` are listed, the latter ending with ` (arguments: topic, length)`. They are sorted among the bundled prompt commands, and the column is 35.
      - At column 35, `/clear` also takes two rows. The window rule held at all 84 positions checked.
      - Tab completes `/mcp__probe__summarize-notes ` with the hint `[topic] [length]`.
    - Observed, approved: resources appear in the @ list as `◇ probe:<uri>` with a description, after the files and before the agents.
      - Tab replaces the query with the longest common prefix of the suggestions, here `@probe:probe://notes/`.
      - Enter inserts `@probe:probe://notes/archive` and a space.
    - Observed, approved: the server received `server/discover` (answered "method not found"), `initialize` (protocol 2025-11-25), `notifications/initialized`, `prompts/list` and `resources/list` at every launch. It received `resources/templates/list` at the first `@`. It never received `tools/list`, `prompts/get` or `resources/read`.
    - Negative path, rejected: the server never starts. `/probe` gives no match, `@probe` gives no suggestion, and the bare `@` lists only files and agents.
15. **The classic renderer.** [classic-renderer-120x40](../../../fixtures/discovery/classic-renderer-120x40.json), evidence `19010151-b103-45d1-a9d4-d6502b8f3bac`.
    - Invocation: `/tui classic` with Enter. In the relaunch: `/`, Up, Down, Down ×80, Esc; `/he` with Down ×10 and Tab; `look at @` with Down ×10 and Esc; `src` with Tab and Esc.
    - Observed: `/tui classic` restarts in place on the main screen buffer. It shows "Switched back to the classic renderer" and the startup notices, then the composer right below the content. It saves `tui: "default"` in `settings.json`, and the relaunch keeps the classic renderer.
    - Observed: the menu opens below the composer, with 19 rows of entries and an indicator row (`↑ a more`, `↓ b more`, or both).
      - 78 entries, the fullscreen list without `/scroll-speed`, in the same order and at the same column 32.
      - The window keeps the selection on its tenth row: top = selected - 9, clamped. That held at all 83 positions checked.
      - Only the selected entry wraps a long description, and one fewer entry is shown then. Others are cut with `…`. In the unscrolled `/he` list, `/doctor` wraps unselected.
    - Observed: the @ list has the same rows as fullscreen, with backslash paths outside git. Tab on `@src` completes the common prefix `@src\`.
    - Negative path: Esc closes the menu or list and keeps the draft. No request was made.
16. **A submitted @ file mention, in git and outside git.** [mention-submit-120x40](../../../fixtures/discovery/mention-submit-120x40.json), evidence `a92b43db-0afc-4e8c-98cc-ccc273189494`.
    - Preconditions: the workspace of entry 6 (nested files and an ignored `secret.log`). It is either a git repository (`git init`, `git add -A`, git on `PATH`) or not one (no git).
    - Invocation: outside git: `@` with Down ×14, Esc; `@sec`; `@app` with Down ×3 and Tab; `@probe`. In git: `@sec`, `@app`. Both: `look at @READ`, Down, Enter, `please`, Enter.
    - Observed, outside git: the bare `@` lists six top-level entries from disk, then the six agents. A query also offers the ignored `secret.log`, since the ripgrep listing ignores `.gitignore`. Nested paths use backslashes, as in `src\app\util.rs`.
    - Observed, in git: the ignored file is never offered, and nested paths use `/` inside, as in `src/app/main.rs`.
    - Observed: Tab replaces the query with the longest common prefix of the suggestions, `src\app\`, not with the selected entry.
    - Correction (entry 24): outside git, `@app` lists `src\app\util.rs` and `src\app\main.rs` in either order. The fixture records them as `{tiedFile 1}` and `{tiedFile 2}`, and Down ×3 selects them in the order drawn. In git the order is fixed: `src/app/main.rs` first. Two new runs outside git and two in git (`5efc55bc-…`) agreed with the corrected fixture.
    - Observed: Enter inserts `README.md` and a space. After submission, the transcript shows `⎿  Read README.md (3 lines)` before the reply.
    - Observed: two requests.
      - First, a session-naming request with the small model and no tools, whose `<session>` holds the prompt as typed.
      - Then the turn, which sends the file as if the model had called Read.
        - A user message with string content names the Read call with `{"file_path": "<workspace>\\README.md"}`.
        - The next user message holds the Read result, each line numbered with a tab, then in git only a git status reminder (branch `master`, seven `A  <path>` lines, no commits), then the attribution reminder, then `look at @README.md please` exactly as typed.
        - A trailing `system`-role message holds the environment block, with `Is a git repository: true` or `false`.
    - Negative path: `@probe` offers nothing outside git. No workspace path matches, and with no commands, skills or agents in the profile, no absolute configuration path is indexed (compare entry 13).
17. **Session files as timed effects.** `sessionFiles` in [slash-menu-120x40](../../../fixtures/discovery/slash-menu-120x40.json), and `timedFiles` and a normalization in every fixture under `fixtures/discovery/` (esc-in-filtered-menu has the normalization only). Evidence `3790c10e-7fdf-4a25-aa05-f410118b389d` and `5efc55bc-0612-4c5c-bad2-d1797bc287fc`.
    - Preconditions: the slash-menu case at 120x40 in conhost, with the profile watcher (see the conditions for entries 17-23).
    - Invocation: two fresh relaunches, each running the steps of entry 1: `/`, Up, Down, Down ×79, Esc, Esc 600 ms later, then Ctrl+C twice.
    - Observed: the key file is written at -193 / -188 ms, through a temporary file renamed within 5 ms. It is not rewritten.
    - Observed: `sessions/{pid}.json` is created at -126 / -120 ms, without a status. It is rewritten once at +23 / +28 ms, which adds status `idle`, `updatedAt` and `statusUpdatedAt`. Nothing else rewrote it while the menu was used.
    - Observed: both files are removed at exit, about 12 ms after the second Ctrl+C and about 35 ms before the process ends. `.claude.json`'s exit write comes after the removal.
    - Observed, from the step snapshots of all 134 C03 launch captures: `sessions/{pid}.json` is also rewritten when a panel opens (status `waiting`, `waitingFor: "dialog open"`) and closes (`idle`), when a prompt or command is submitted, on `/clear` (new `sessionId`) and on `/rename` (`name`, `nameSource: "user"`).
    - Re-measured with the watcher in 64 processes (`5efc55bc-…`, see the conditions for entries 24 and 25). This replaces two readings from step snapshots, which had a first launch and a classic relaunch differ. Each range is the smallest and largest value seen, not a bound (see Timed effects above).
      - A launch that starts with onboarding has the shape of a relaunch (16 launches, 4 of them with the MCP server dialog). The key file came before the first screen, 50-63 ms before the theme picker's first frame. `sessions/{pid}.json` was created without a status 103-171 ms before the composer's first frame, which was 66-146 ms after the Enter that closed the last dialog. It was rewritten with `idle` 22-54 ms after the frame.
      - Fullscreen relaunches (44) confirm the two runs above: the key file came 127-230 ms before the frame, the creation 95-145 ms before it and the `idle` rewrite 19-54 ms after it.
      - In the classic renderer the composer is drawn before `sessions/{pid}.json` exists. In both classic relaunches, and in both processes that `/tui classic` started, it was created without a status 36-38 ms after the first frame and rewritten with `idle` 60-62 ms after it. The key file came 113-137 ms before the frame.
      - `/tui classic` set `busy` 36 ms after its Enter and removed both files 75-82 ms after it. The new process wrote its key file 308-312 ms after the Enter.
      - A submission set status `busy` 35-65 ms after its Enter (16: 12 prompts with a file mention, 2 `/rename` and 2 `/tui classic`), then `idle` 26-196 ms later, when the command or turn ended. `/rename` wrote the name 42-44 ms after its Enter, between the two. Other kinds of submission were not timed.
      - No other write came between the creation and the `idle` rewrite. In 7 processes the watcher saw the new file a second time with the same content and last-write time. It had first read a size of 0 from the directory entry; no second write took place.
    - Fixtures: every session-file entry moved out of `files` into a sibling `timedFiles` list. Each fixture's normalizations say that these are observed but not compared and describe the order of the writes. `sessionFiles` alone gives the times, as the ranges observed.
      - esc-in-filtered-menu has no `timedFiles`: in both runs of `a8461d81-…`, none of its listed steps changed a session file (read, not re-measured). It now has the normalization of the other fixtures with step lists only.
      - The onboarding launches of mcp-prompts-and-resources-120x40 and the classic relaunch of classic-renderer-120x40 lacked `modified sessions/{pid}.json`. They now list it, as the watcher saw it in every such launch.
    - Negative path: a forced kill leaves both files ([forced-kill-mid-frame](../../../fixtures/terminal/forced-kill-mid-frame.json)). This was not re-measured here.
    - Finding: ADR 0015 says `sessions/{pid}.json` is "added once a launch reaches the composer, rewritten twice in its first second". In all 66 watched processes, first launches included, it was created and then rewritten once at start-up. The creation came before the composer's first frame in the fullscreen renderer and after it in the classic renderer.
      - The ADR puts the file-watch probe at 0.1-0.3 s after the first frame, kept about 0.25 s. In these processes it appeared 79-137 ms after the frame and was kept 310-375 ms (observed ranges).
      - `sessionFiles.adr0015Wording` records both; the ADR is unchanged.
18. **File-name placeholders and `proxyEvents`.** `sessionFiles.placeholders` in [slash-menu-120x40](../../../fixtures/discovery/slash-menu-120x40.json), and [user-commands-120x40](../../../fixtures/discovery/user-commands-120x40.json). Evidence `3790c10e-7fdf-4a25-aa05-f410118b389d`, which scans the captures of the 17 earlier C03 evidence directories, `34f864a2-…` and `8b5c9d57-…` among them.
    - Invocation: read-only scans of the 106 earlier launch captures and the 28 of this wave.
    - Observed: `{pid}` is the decimal process ID. Every session file name in every capture starts with the measured process's ID, except in launch 2 of entry 15, where `/tui classic` restarts the process and the new pair carries the new ID.
    - Observed: `{hash}` is 64 lower-case hexadecimal digits, the SHA-256 of the lower-cased `messagingSocketPath` in `sessions/{pid}.json` (`\\.\pipe\LOCAL\cc-msg-` and 32 hexadecimal digits). This held for every key file, the restarted process's included.
    - Observed: `{timestamp}` in `backups/.claude.json.backup.{timestamp}` is the backup's time in Unix milliseconds, 13 digits. All 70 backup names fall within their launch's wall-clock span.
    - Observed: in mcp-prompts-and-resources-120x40, the MCP log's `{timestamp}` is a UTC time written as `YYYY-MM-DDTHH-MM-SS-mmmZ`, and the temporary directory's `claude/{hash}/` holds 16 hexadecimal digits, the same in every launch of a run. That fixture now defines both. The new fixtures call them `{logTimestamp}` and `{tempKey}`.
    - Observed: user-commands-120x40 recorded no proxy traffic in its measured launches (only the responder's `listening` record). The key is now `proxyEvents`, as in the other fixtures; the value stays `[]`.
    - Negative path: none. The scans found no name that breaks these definitions, apart from the restart above.
19. **Key form behind the small-model requests.** `helperModel` and the last `conditions` item in [mention-submit-120x40](../../../fixtures/discovery/mention-submit-120x40.json) and [project-commands-120x40](../../../fixtures/discovery/project-commands-120x40.json). Evidence `a92b43db-0afc-4e8c-98cc-ccc273189494` and `02f67bad-1b22-4321-b679-1d8331f38407` (their drivers and mock logs). `3790c10e-7fdf-4a25-aa05-f410118b389d` holds the reading.
    - Mode: interactive, S2/S3, mock.
    - Invocation: read the key the drivers set and the headers the mock logged. Do the same for entry 3 (`44ecd0ea-…`), entry 7 (`e356c57d-…`) and entries 22 and 23 of this wave.
    - Observed: every driver set `ANTHROPIC_API_KEY` to a dummy key beginning `sk-ant-api03-`, and none set `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_SMALL_FAST_MODEL` or `ANTHROPIC_DEFAULT_HAIKU_MODEL`. The mock logged the key as `x-api-key`, with no `Authorization` header.
    - Observed: with that key, the session-naming request (no tools) goes to `claude-haiku-5-5`, and the turn to `claude-opus-5-5`. Entries 22 and 23 confirmed this in all 12 submissions.
    - Static reading of the pinned build: with `ANTHROPIC_BASE_URL` at the mock, the naming request goes to the small model only for a key beginning `sk-ant-api`, or when `ANTHROPIC_SMALL_FAST_MODEL` or `ANTHROPIC_DEFAULT_HAIKU_MODEL` is set. Otherwise it goes to the main model.
    - Negative path: with `sk-dummy-…` (`8222dcf0-…`, C09) and `sk-ant-dummy-…` (the C05 re-verification, wave 3 report finding 3), the naming request went to `claude-opus-5-5`.
    - No re-measurement was needed, since every driver records the key form. Which model Ryuzi uses for names, if any, follows [ADR 0007](../../../docs/adr/0007-no-model-request-before-a-submitted-prompt.md).
20. **Command menu, 80x24.** [slash-menu-80x24](../../../fixtures/discovery/slash-menu-80x24.json), evidence `d55afd32-8c06-483d-9607-f5f72d2689cb`.
    - Preconditions: built-in commands and bundled skills only, an empty workspace, conhost at 80x24.
    - Invocation: `/`, Up, Down, Down ×79, Esc, Backspace; `/he`, Down ×10, Left, Esc, Esc 1.5 s later, a 1.2 s wait, then Esc Esc; `/mo`, Esc, Backspace ×3, then Ctrl+C twice.
    - Observed: the menu uses rows 15-19, directly above the composer's top rule on row 20. The composer is on row 21 and the footer on row 23. It holds the same 79 entries in the same order as at 120x40.
    - Observed: descriptions start at column 32, as at 120x40, and use cells 32-77. A longer description wraps at a word boundary onto a second row at column 32 (51 after `[dynamic workflow] `). A description longer than two rows is cut with `…` (`/deep-research`, `/doctor`). 33 entries take two rows, against 3 at 120x40.
    - Observed: the window is the five-row rule of entry 1. A two-row entry that does not fit is left out, and the window is drawn bottom-aligned, so the open menu leaves row 15 blank. The rule matched all 82 positions in each run. Up wraps to `/workflow-authoring`, and the 79th Down returns to `/add-dir`.
    - Observed: `/he` gives the ten matches of entry 2 in the same order, and the 10th Down wraps to `/help`. Left moves the cursor without changing the menu. Esc closes the menu and keeps `/he` and the cursor.
    - Observed: the next Esc shows `esc again to clear` on row 19, ending at cell 77. It is gone about 1.2 s later. Esc Esc clears the draft and writes `/he` to `history.jsonl`.
    - Observed: `/mo` gives `/model`, `/mobile`, `/auto-mode-setup` and `/memory` on rows 16-19. The process exits 0 and leaves the main screen empty. No request is made.
    - Correction (entry 25): the launch's file list now has `.claude.json`'s exit write, which its last step already listed. Both runs of `d55afd32-…` show it, read without re-measuring.
    - Negative path: Backspace on a lone `/` closes the menu.
21. **@ mention list, 80x24.** [mention-list-80x24](../../../fixtures/discovery/mention-list-80x24.json), evidence `de936c4b-c09b-42b2-bf44-c881b0e3a61b`.
    - Preconditions: the workspace of entry 16, outside git, at 80x24.
    - Invocation: `@`, Down ×14, Esc, Backspace; `look at @sec`, Esc; `@src`, Down ×2, Tab, Esc; `@`, Backspace; then Ctrl+C twice.
    - Observed: `@` lists `.gitignore`, `docs\`, `notes.txt`, `README.md` and `secret.log` on rows 15-19, with nothing selected. The full list has six top-level entries, then the six built-in agents, and the 13th Down wraps. The window keeps the selection on row 17 where it can.
    - Observed: agent rows start their description at column 34, as at 120x40, and cut it to end at cell 77 with `…`.
    - Observed: `look at @sec` offers only `secret.log`, on row 19, since outside git the ignored file is offered. `@src` lists `src\`, `src\app\` and `src\lib.rs`, then `src\app\util.rs` and `src\app\main.rs` in either order (entry 24; `{tiedFile 1}` and `{tiedFile 2}` on rows 18 and 19).
    - Observed: Tab replaces the query with the common prefix `@src\`. The list stays open with the selection on `src\app\`.
    - Observed: nothing is written but the exit write of `.claude.json`, and no request is made. The launch's file list now has that exit write too (entry 25).
    - Re-measured (`5efc55bc-…`): two new runs agreed with the corrected fixture. Both drew `util.rs` first.
    - Negative path: Esc closes the list and keeps the typed text. Backspace on a lone `@` closes it.
22. **Submitted @ mention breadth.** [mention-breadth-120x40](../../../fixtures/discovery/mention-breadth-120x40.json), evidence `ec4ec5b9-f6e4-4c15-8cdd-c337d6bf7e98`.
    - Preconditions: the workspace of entry 16 outside git, plus `my notes.txt` (two lines), and `outside.txt` (two lines) in the run directory. The mock records every request.
    - Invocation, one relaunch each: `look at @src`, Down, Enter, `please`, Enter; `look at @notes.txt#L2-4 please`, Enter; `look at @my`, Down, Enter, `please`, Enter; `look at @..\outside.txt please`, Enter.
    - Observed, directory: Enter inserts `@src\` and a space. The transcript shows `⎿  Listed directory src\`. The turn carries a user message naming a Bash call with `{"command": "ls '<abs>\\src'", "description": "Lists files in <abs>\\src"}`, then a user message whose reminder holds `app\nlib.rs\n` (the directory's own entries, sorted, no trailing `\`, no recursion), the attribution reminder and the prompt as typed.
    - Observed, line range: `@notes.txt#L2-4` is read with `{"file_path": <abs>, "offset": 2, "limit": 3}`, and the result holds lines 2 to 4 with their own numbers. The transcript shows `Read notes.txt (3 lines)`.
    - Observed, path with spaces: the suggestion shows `my notes.txt`, and Enter inserts `@"my notes.txt"` and a space. The Read input names the absolute path unquoted. The transcript shows `Read my notes.txt (2 lines)`.
    - Observed, outside file: `@..\outside.txt` is read with no prompt. The Read input names the file's absolute path in the run directory, and the transcript shows `Read ..\outside.txt (2 lines)`.
    - Observed: each submission sends two requests. First the session-naming request to `claude-haiku-5-5`, with no tools and the prompt in `<session>`. Then the turn to `claude-opus-5-5`, with 15 tools and a trailing `system`-role environment block (`Is a git repository: false`). After exit, the main screen keeps the two-line resume hint.
    - Correction (entry 24): in the directory case, rows 34 and 35 hold `src\app\util.rs` and `src\app\main.rs` in either order (`{tiedFile 1}` and `{tiedFile 2}`). Two new runs (`5efc55bc-…`) agreed with the corrected fixture in every launch.
    - Negative path: none refused. Whether a path that permissions deny is refused was not exercised.
23. **Agent and MCP resource mentions on submit.** [agent-and-resource-mentions-120x40](../../../fixtures/discovery/agent-and-resource-mentions-120x40.json), evidence `35737716-8106-4184-acbb-9d6d86c96eaf`.
    - Preconditions: a workspace agent `probe-agent` and the approved stdio server `probe` with two text resources (see the conditions for entries 17-23). The mock records every request.
    - Invocation: in launch 2, `@probe-ag`, then `@"probe-agent (agent)" say hello` typed into an empty composer, then Enter. In launch 3, `@archive`, Down, Enter, `summarize it`, Enter.
    - Observed: `@probe-ag` lists the agent file by its relative path, the agent, the agent file by its absolute path, and both resources. The description column is 36, which is 6, plus the longest label that has a description (`probe:probe://notes/archive`), plus 3.
    - Observed, agent: there is no attachment row and no file read. The trailing `system`-role message starts with a sentence asking the model to invoke `probe-agent`, then the environment block. The prompt is sent as typed, and the turn goes to the main model with the usual 15 tools.
    - Observed, resource: Enter inserts `@probe:probe://notes/archive` and a space. On submit, the server receives `resources/read` with `{"uri": "probe://notes/archive"}` once, before the turn. The transcript shows `⎿  Read MCP resource archive from probe`. The trailing `system`-role message starts with the resource's text, framed as its full contents with an instruction not to read it again, then the environment block.
    - Observed: the server received `server/discover`, `initialize`, `notifications/initialized` and `resources/list` at each launch, and `resources/templates/list` at the first `@`. It never received `tools/list` or `prompts/list`.
    - Negative path: the agent mention adds no request of its own, and no request names the agent's file or body.
24. **Order of tied @ matches outside git.** `{tiedFile 1}` and `{tiedFile 2}` in [mention-list-80x24](../../../fixtures/discovery/mention-list-80x24.json), [mention-breadth-120x40](../../../fixtures/discovery/mention-breadth-120x40.json) and [mention-submit-120x40](../../../fixtures/discovery/mention-submit-120x40.json). Evidence `5efc55bc-0612-4c5c-bad2-d1797bc287fc`.
    - Preconditions: the workspace of entry 16 outside git (see the conditions for entries 24 and 25).
    - Invocation: the steps of entries 16, 21 and 22, two runs each. Then 24 relaunches of `@src` (`look at @src` at 120x40) with Down ×2, Tab and Esc, and `@app` with Down ×3 and Tab: 12 at 80x24 and 12 at 120x40. Then 300 calls of the comparator's embedded ripgrep on that workspace.
    - Observed: `src\app\util.rs` and `src\app\main.rs` match `@src` and `@app` equally well. 30 relaunches drew them. `util.rs` came first in 29. In one, at 120x40, `main.rs` came first, in both of that process's lists. The wave 4 verifier saw `main.rs` first in 1 of 6 relaunches.
    - Observed: within a process the order never changed, and Down selected the rows in the order drawn. Tab completed the common prefix in either order.
    - Static reading: outside git the @ file index is ripgrep's `--files --follow --hidden` listing, not sorted, so a tie keeps the order of ripgrep's parallel walk. The embedded ripgrep listed `main.rs` first in 6 of 300 calls, in 56 distinct orders of the 8 files.
    - Observed, in git: the index is git's sorted list. Both new git runs put `src/app/main.rs` first, as in entry 16.
    - Fixtures: the tied rows, and the selections and Tab rows over them, are `{tiedFile 1}` and `{tiedFile 2}`. Either order is accepted, and a normalization in each fixture says why. The eight full runs agreed with the corrected fixtures.
    - Negative path: none. Which file a user sees first can differ between two launches of the same workspace.
25. **File-watch probe and exit write in launch-level file lists.** `timedTemp` in every launch-level list under `fixtures/discovery/` (23 lists in 12 fixtures), `sessionFiles.fswatchProbe` in [slash-menu-120x40](../../../fixtures/discovery/slash-menu-120x40.json), and `files` in [slash-menu-80x24](../../../fixtures/discovery/slash-menu-80x24.json) and [mention-list-80x24](../../../fixtures/discovery/mention-list-80x24.json). Evidence `5efc55bc-0612-4c5c-bad2-d1797bc287fc`, and `d55afd32-…` and `de936c4b-…`, read without re-measuring.
    - Invocation: the watcher of entry 17 also polled the temporary directory's `claude/` tree in every launch of entry 24's evidence (64 processes).
    - Observed: every process added `claude/fswatch-probe-{hex12}/` and its file `probe` 79-137 ms after the composer's first frame. That held for first launches, classic relaunches and the process that `/tui classic` started. The file changed once (2 processes) or twice (62), and both were removed 393-512 ms after the frame. This is before any first input, so no step snapshot shows the probe. These ranges are observed, not bounds: the verification of `54a402e` saw the probe appear 77.1-146.6 ms after the frame and kept up to 376.5 ms.
    - Static reading: the settings watcher checks that file watching works. It creates the directory (`{hex12}` is 6 random bytes in hexadecimal) and the file holding `0`, then watches the file. It writes a counter every 100 ms until the watcher fires (for at most 1.5 s), closes the watcher 200 ms later and removes the directory.
    - Fixtures: each of the 23 launch-level `timedFiles` lists, in 12 fixtures, now has a sibling `timedTemp` listing the probe's five changes. The 8 fixtures with step lists only, slash-menu-120x40 and esc-in-filtered-menu among them, say the same in a normalization. The probe is observed but not compared (ADR 0015).
      - In mcp-prompts-and-resources-120x40 the temp lists keep their earlier entries. In the rejected first launch that is `added claude` alone. The watcher did not poll the temporary directory's top level, so what creates `claude/` was not measured.
    - Observed: in slash-menu-80x24 and mention-list-80x24 the last step lists `.claude.json`'s exit write. Both runs of their evidence (`d55afd32-…`, `de936c4b-…`) show it, as do the two new runs of entry 21. The launch-level `files` now list it too.
    - Negative path: a process that exits before the probe settles leaves the directory (ADR 0015). Not exercised here.
26. **@ list in a git repository with commits.** [mention-list-git-commits-120x40](../../../fixtures/discovery/mention-list-git-commits-120x40.json), evidence `c3ff8ec3-55f6-42c6-908e-29faab9a00b8` (`run-gitc-1`, `run-gitc-2`, `run-gitu-1`, `run-gitu-2`).
    - Mode: interactive, fullscreen, 120x40, git on `PATH`, seeded onboarding.
    - Preconditions: the workspace of entry 16 as a repository with two commits and a clean tree. Control: the same files after `git init` and `git add -A` only, the state of entry 16's git case.
    - Invocation: `@`, Down ×14, Esc; `@sec`; `@app`, Down ×3, Tab; `@src`, Down, Tab, Esc.
    - Observed: the bare `@` lists the top level as read from disk, `.git\` and the ignored `secret.log` included: `.git\`, `.gitignore`, `docs\`, `notes.txt`, `README.md` on rows 31-35, then `secret.log`, `src\` and the six built-in agents. The 14th Down wraps.
    - Observed: `@sec` offers nothing, with no "no match" row. `@app` lists `src/app\`, `src/app/main.rs`, `src/app/util.rs`: git's paths with `/` inside, a directory row ending with `\`, and git's sorted order.
    - Observed: Tab after `@app` inserts the common prefix `src/app`, with no trailing separator, and keeps the list open with the selection on the third row.
    - Observed: `@src` lists `src\`, `src/app\`, `src/lib.rs`, `src/app/main.rs`, `src/app/util.rs`. Down selects `src\`. Tab inserts `@src\` and closes the list, since the common prefix `src` is no longer than the query. Esc then arms "esc again to clear", gone about 500 ms later.
    - Observed: every row, selection and drawn cursor equals the uncommitted control's. Commits change nothing in the @ list. No request; nothing written but the session files and the probe.
    - Static reading: in git, the @ file index is `git -c core.quotepath=false ls-files --recurse-submodules` in the repository root, plus `git ls-files --others --exclude-standard` added in the background; ignored files never enter it.
    - Negative path: the ignored file is never offered for a query. After Tab closes the list on `@src\`, no suggestion follows, since the tracked paths use `/`.
27. **A workspace in a repository subfolder, and a linked worktree.** [git-subfolder-and-worktree-120x40](../../../fixtures/discovery/git-subfolder-and-worktree-120x40.json), evidence `c3ff8ec3-…` (`run-sub-1`, `run-sub-2`, `run-wt-1`, `run-wt-2`). Re-measured after the verification of `4f3e296` in `1bf62380-7bb7-414b-b899-6baf73ebf493` (`run-sub-1`, `run-sub-2`, `run-wt-1`, `run-wt-2`, `run-sec-sub-1`, `run-sec-sub-2`, `run-sec-wt-1`, `run-sec-wt-2`).
    - Mode: interactive, fullscreen, 120x40, git on `PATH`, seeded onboarding.
    - Preconditions, subfolder: a repository with one commit holding entry 16's files, `.claude/commands/root-cmd.md`, `sub/sub-notes.txt`, `sub/deep/leaf.rs` and `sub/.claude/commands/sub-cmd.md`. The launch folder is `sub`. The seed trusts the repository root, the key that the trust check reads inside a repository (F09, `trust-git-subfolder-and-home`).
    - Preconditions, worktree: `git worktree add -b wt-branch` of a repository with one commit holding entry 16's files and `.claude/commands/probe-cmd.md`. The worktree's `.git` is a file holding `gitdir: <main>/.git/worktrees/wt`. The launch folder is the worktree. The seed trusts both the worktree and the main repository.
    - Invocation, subfolder: `@`, Down ×10, Esc; `@READ`; `@leaf`; `@app`, Down ×3, Tab; `@sec`; `@notes`; `/`, Up, Esc; `/root-c`; `/sub-c`.
    - Invocation, worktree: `@`, Down ×14, Esc; `@sec`; `@app`, Down ×3, Tab; `@READ`; `/`, Up, Esc; `/probe-c`.
    - Invocation, re-measurement: both launches unchanged, two runs in each of two run-directory forms. In form A, as in `c3ff8ec3-…`, the path of the run directory holds an `s` (in the probe root's name) but no folder down to the launch folder holds `s`, `e` and `c` in that order. In form B the run directory's own name starts with `sec-`. A third launch typed `@sec` and pressed Down until the selection wrapped, to read the whole list.
    - Observed, subfolder: the bare `@` lists the launch folder's own entries from disk (`.claude\`, `deep\`, `sub-notes.txt`), then the agents; the 10th Down wraps. A query lists git's tracked files relative to the launch folder, with backslashes: `..\README.md`, `deep\leaf.rs`, `..\src\app\`, `..\src\app\main.rs`, `..\src\app\util.rs`. `@notes` gives `..\notes.txt` above `sub-notes.txt`. Tab after `@app` inserts `@..\src\app\` and keeps the list open.
    - Observed, subfolder: `@sec` offers no path relative to the launch folder, and not the ignored file. Every row is an absolute path: one of the two loaded project command files, which the comparator indexes as configuration files (compare entry 13), or a folder that holds one of them, at any depth short of the drive root. Each of these paths that holds `s`, `e` and `c` in that order is offered, so which rows appear, and their order, depend on the run directory's path.
      - Form A: six entries, the `.claude\` folders of the repository root and of the launch folder, their `commands\` folders and the two command files. Rows 31-35 show the first five, as in `c3ff8ec3-…`.
      - Form B: nine entries. The run directory, `repo\` and the launch folder come first, then the six of form A in another order: the four folders, shortest first, then the launch folder's command file and the root's.
      - The verification's runs (`ab3ed384-…`, `sub-1` and `subx-1`), whose label folder's path held `s`, `e` and `c`, listed that folder too: ten entries.
    - Observed, subfolder: the menu opens as in entry 1. `/root-c` offers `/root-cmd` and `/sub-c` offers `/sub-cmd`, both with ` (project)`: the commands of the repository root and of the launch folder both load.
    - Observed, worktree: the bare `@` lists `.git` without a trailing `\` (it is a file), and no `secret.log`, which was never committed. Queries give git's own paths with `/`, as at an ordinary repository root, and Tab after `@app` inserts `@src/app`. `/probe-c` offers the project command.
    - Observed, worktree: `@sec` gives the tracked `.claude/commands/probe-cmd.md` and absolute paths: the worktree's loaded command file and the folders that hold it, as far as their paths hold `s`, `e` and `c` in that order. These depend on the run directory's path, as in the subfolder.
      - Form A: the tracked path, then the worktree's `commands\` folder and the file, on rows 33-35.
      - Form B: six entries. The run directory comes first, then the tracked path, the worktree folder, its `.claude\` and `commands\` folders and the file.
      - The verification's runs: seven entries, with the label folder too. `wt-1` drew the run directory above the worktree folder, and `wtx-1`, whose run directory's name is one character longer, drew them in the other order.
    - Observed: the comparator wrote its session statistics in `.claude.json` under the repository root's key in the subfolder case, and under the main repository's key, not the worktree's, in the worktree case. The worktree's seeded key kept only the seed.
    - Static reading: the index runs `git ls-files` in the repository root that the launch folder belongs to, and maps each path with `path.relative(launch folder, root + path)` unless the launch folder is the root.
    - Static reading: a query also searches the absolute paths of the configuration markdown files the comparator loads (commands, agents, output styles, skills, workflows and routines; project folders from the launch folder upward) and every folder that holds an indexed path. An entry matches when it holds the query's characters in order, ignoring case for a query without capitals. A fuzzy score ranks the matches: it favors consecutive characters, characters after a separator, and shorter paths, and equal scores keep the index's order. At most 15 are offered.
    - Check: a scratch model of that index and ranking, kept in the evidence's `driver/`, gives every `@sec` list of the three forms, entries and order.
    - Fixture: the `@sec` steps compare only rows 36-39. Rows 31-35 are `pathDependentRows`: recorded for each form, with the whole list, and not compared. `@READ`, `@leaf`, `@app` and `@notes` matched no absolute path in any form. A normalization says that their rows hold only for run directories whose paths add no match.
    - Observed, re-measurement: in all eight runs every other row, selection, drawn cursor, file change, profile key and proxy event equals the fixture's.
    - Negative path: the ignored file is not offered for a query from a subfolder either. No request, no proxy connection.
28. **A submitted @ mention in a repository with commits and changes.** [mention-submit-git-changes-120x40](../../../fixtures/discovery/mention-submit-git-changes-120x40.json), evidence `c3ff8ec3-…` (`run-gitmod-1`, `run-gitmod-2`).
    - Mode: interactive, fullscreen, 120x40, git on `PATH`, mock provider.
    - Preconditions: the workspace of entry 16 as a repository with two commits (`bc50565 Add probe workspace`, `edb7814 Extend the guide`; fixed content, author, dates and messages, so the hashes recur). Then `README.md` gained an uncommitted line and `draft.txt` was left untracked.
    - Invocation: `@draft`; `look at @READ`, Down, Enter, `please`, Enter.
    - Observed: `@draft` offers the untracked `draft.txt`, which git's untracked list adds to the index.
    - Observed: the transcript shows `⎿  Read README.md (4 lines)`. The Read result is the working tree's content, numbered, the uncommitted line included.
    - Observed: the git status reminder sits between the Read result and the attribution reminder. Current branch `master`; main branch `main` (no remote, no `main` branch); git user `Probe User`; status ` M README.md` and `?? draft.txt`; recent commits `edb7814 Extend the guide` and `bc50565 Add probe workspace`, newest first. The trailing environment block says `Is a git repository: true` and shell `bash`.
    - Observed, read from `5efc55bc-…` (`run-subgit-1`): in entry 16's repository, with no `user.name` and no commit, the reminder has no git user line and an empty recent-commits list.
    - Static reading: status is `git status --short` (cut at 2000 characters), recent commits `git log --oneline -n 5`, the user `git config user.name`; the context is left out when the folder is not trusted.
    - Negative path: none refused. More than five commits, a long status, staged changes, a detached HEAD and a remote were not exercised.
29. **The classic renderer at 80x24.** [classic-renderer-80x24](../../../fixtures/discovery/classic-renderer-80x24.json), evidence `c3ff8ec3-…` (`run-classic80-1`, `run-classic80-2`).
    - Mode: interactive, classic renderer (seeded `tui: "default"`), 80x24 from launch 1 on, no git.
    - Preconditions: the workspace of entry 16 outside git.
    - Invocation: `/`, Up, Down, Down ×80, Esc; `/he`, Down ×10, Tab, Esc; `look at @`, Down ×13, Esc; `src`, Tab, Esc.
    - Observed: the header takes rows 0-2 and the composer rows 5-7, with the footer on row 8. The menu replaces the footer: entries on rows 8-18 (11 rows) and an indicator on row 19 (`↓ b more`, `↑ a more`, or both two spaces apart).
    - Observed: the 78 entries of entry 15 in the same order, without `/scroll-speed`, descriptions at column 32. An unselected description that does not fit is cut to end at cell 77 with `…`. The selected entry's description wraps at a word boundary onto a second row at column 32 (cut with `…` after two rows), and one entry fewer is shown then. 33 entries wrapped when selected.
    - Observed: the window's top is the selected index minus 5, clamped to the list (at 120x40, minus 9 with 19 rows). The rule held at all 83 positions in both runs. Up wraps to `/workflow-authoring` and the next Down to `/add-dir`; in the Down ×80 run, the 78th press returns to `/add-dir`.
    - Observed: `/he` gives the ten matches of entry 2 on rows 8-17, with no indicator; the 10th Down wraps. Tab completes `/help ` with the hint `[command]` and closes the menu. Esc shows `esc again to clear` at the right of row 8, ending at cell 77.
    - Observed: `look at @` lists six top-level entries and the six agents on rows 8-19, with nothing selected and no indicator. Agent descriptions start at column 34 and are cut to end at cell 77. `src` lists `src\`, `src\app\`, `src\lib.rs` and the tied `util.rs` and `main.rs` (entry 24). Tab completes `@src\` and keeps the list open. No request; nothing written but the session files and the probe.
    - Negative path: Esc closes the menu or the list and keeps the draft.
30. **Mention file kinds.** [mention-file-kinds-120x40](../../../fixtures/discovery/mention-file-kinds-120x40.json), evidence `c3ff8ec3-…` (`run-kindsno-1`, `run-kindsno-2`, `run-kindsgit-1`, `run-kindsgit-2`).
    - Mode: interactive, fullscreen, 120x40, mock provider; outside git (git not on `PATH`) and in a repository with one commit.
    - Preconditions: `README.md`, `.gitignore` listing `ignored.log`, `ignored.log`, `blob.bin` (41 bytes with NUL bytes), `big.txt` (300000 bytes, 3000 lines), `empty.txt` (0 bytes) and `folder\` with `a.txt` and `b.txt`.
    - Invocation: launch 2: `@`, Down ×15, Esc; `@ign`; `@blob`; `@big`; `@empty`; `@fold`. Launches 3-7, one each: `look at @<name> please` typed in one write, then Enter, for `ignored.log`, `blob.bin`, `big.txt`, `empty.txt` and `folder\`.
    - Observed, list: every kind is offered. The bare `@` lists the top level from disk, the ignored file included (and `.git\` in git). Outside git `@ign` offers `ignored.log` above `.gitignore`; in git it offers only `.gitignore`. `@fold` gives `folder\` and its two files, tied outside git and as `folder/a.txt`, `folder/b.txt` in git.
    - Observed, ignored file: typed in full, it is read and attached in both cases: `Read ignored.log (1 line)`, a Read call and its numbered result. `.gitignore` only keeps it out of the suggestions.
    - Observed, binary file: nothing is attached. No transcript row, no Read call or result; the prompt is sent as typed.
    - Observed, file over the Read limit: `⎿  Referenced big.txt (not read: too large, 293KB)`. No Read call. The trailing `system`-role message starts with a note naming the file's absolute path and size and telling the model to read it in portions.
    - Observed, empty file: `Read empty.txt (1 line)`; the Read result holds only the comparator's empty-file warning.
    - Observed, directory: `Listed directory folder\` and a Bash `ls` call with `a.txt` and `b.txt`, as in entry 22.
    - Observed, in git: each turn also carries the git status reminder (`(clean)`, the one commit). Each submission sends the naming request first.
    - Static reading: Read's limits are 262144 bytes and 25000 tokens by default.
    - Negative path: the binary mention is dropped without a notice. A file between the token and byte limits, images and PDFs were not exercised.
31. **Busy and idle for other submissions.** [submission-status-timing-120x40](../../../fixtures/discovery/submission-status-timing-120x40.json) (`sessionTimeline` per launch), evidence `c3ff8ec3-…` (`run-busy-1`, `run-busy-2`). Observed only, under [ADR 0015](../../../docs/adr/0015-compare-persistent-files-not-transient-ones.md).
    - Mode: interactive, fullscreen, 120x40, mock provider (a streamed `ok` at once), the watcher on `sessions/`.
    - Preconditions: a workspace with `README.md`, the agent `.claude/agents/probe-agent.md` and the command `.claude/commands/probe-cmd.md`; no git.
    - Invocation, one relaunch each, typed 2.93-2.95 s after the composer's first frame, with Enter 1.63-1.67 s later: `hello there`, Enter; `/help`, Enter, Esc 3.3 s later; `/probe-cmd`, Enter; `@"probe-agent (agent)" say hello`, Enter.
    - Observed: a prompt, a project command and an agent mention each rewrite `sessions/{pid}.json` with `busy` after the Enter and `idle` when the turn ends. Each rewrite changes only `status`, `statusUpdatedAt` and `updatedAt`. Observed ranges, run 1 and run 2, from the Enter: prompt `busy` 132-138 ms and `idle` 179-189 ms; command 136-157 and 189-216 ms; agent mention 134-143 and 181-188 ms.
    - Observed: `/help` never writes `busy`. It writes `waiting` with `waitingFor: "dialog open"` 44-47 ms after its Enter, and `idle`, removing `waitingFor`, 70-79 ms after the Esc.
    - Observed: no other rewrite came between the start-up `idle` and exit, and none changed the name or the session ID. Both files were removed 8-11 ms after the second Ctrl+C.
    - Observed: each turn sends the naming request, then the turn; the agent mention carries the agent mention reminder, and the mock's `ok` ends it without starting the agent.
    - Comparison, same evidence and tool: the 22 file-mention submissions of entries 28 and 30 wrote `busy` 36.1-102.8 ms and `idle` 159.0-307.7 ms after the Enter. These six submissions wrote `busy` later. What delays it was not measured.
    - Negative path: `/help` makes no request and writes no transcript; of the profile, it changes only `history.jsonl`.
32. **Waiting and `/clear`.** [panel-and-clear-status-timing-120x40](../../../fixtures/discovery/panel-and-clear-status-timing-120x40.json) (`sessionTimeline`, `stepFiles`), evidence `c3ff8ec3-…` (`run-wait-1`, `run-wait-2`). Observed only, under ADR 0015.
    - Mode: as entry 31, in one relaunch.
    - Preconditions: a workspace with only `README.md`; no git.
    - Invocation: `/help`, Enter, Esc; `/model`, Enter, Esc; `/clear`, Enter; `hello`, Enter; `/clear`, Enter. Enter came 1.65-1.76 s after the typed text, and each Esc and the next typed command 3.3-6.2 s after the previous key.
    - Observed: opening `/help` wrote `waiting` (`dialog open`) 50-55 ms after the Enter, and closing it wrote `idle` 76-80 ms after the Esc. `/model` did the same: 24-28 ms and 82-84 ms. Esc on the model picker keeps the model and prints `⎿  Kept model as {activeModelLabel} (default)`.
    - Observed: `/clear` writes neither `busy` nor `waiting`. It rewrites the file once, 18-23 ms after its Enter, changing only `sessionId` and `updatedAt`; status stays `idle`, `statusUpdatedAt` is kept, and so is the derived name. The `/clear` after a turn did the same 20-23 ms after its Enter, with a third session ID.
    - Observed: the prompt after `/clear` wrote `busy` 56 ms and `idle` 194-198 ms after its Enter, under the new session ID. It sent one request, with no naming request. Its user message holds the attribution reminder, the local-command caveat, the `/clear` command tags and empty output, then the prompt ([ADR 0027](../../../docs/adr/0027-record-fork-ancestry-as-the-comparator-does.md) makes leaving these out a deliberate difference for Ryuzi).
    - Observed: the first transcript file appeared when `/model` closed, not with `/help`. Each `/clear` modified the old transcript and added the new session's file in the same step.
    - Finding: the verification of `54a402e` reported `busy` 30.7 ms after `/clear`'s Enter (see Timed effects). In both runs here, no `busy` was written for `/clear`; `statusUpdatedAt` did not change. The case that verification timed is not in this evidence.
    - Negative path: Esc on a panel or picker changes nothing but the status.
33. **Agent and resource rows and the run directory.** [agent-mentions-120x40](../../../fixtures/discovery/agent-mentions-120x40.json) and [agent-and-resource-mentions-120x40](../../../fixtures/discovery/agent-and-resource-mentions-120x40.json), restated; evidence `17180a8e-1c4a-4563-89ec-f5dec817ec99`.
    - Mode: interactive, fullscreen, 120x40, seeded onboarding, mock provider, no git.
    - Preconditions: the contributions of both committed fixtures, unchanged. Three run-directory forms, two runs each, in one label folder: A, whose path holds no query's letters in order (`km1`, `km2`; `kq1`, `kq2`); B, whose run directory's own name holds every query (`probe-ag-archive-<n>`; `shared-agent-no-desc-<n>`); C, B's name one character longer.
    - Invocation: the @ steps of agent-mentions-120x40 (`@`, Down ×16, Esc; `@shared`; `@agent`, Down ×3, Enter; `@no-desc`) and a launch that reads the `@shared`, `@agent` and `@no-desc` lists whole. The submissions of agent-and-resource-mentions-120x40 (`@"probe-agent (agent)" say hello`, Enter; `@archive`, Down, Enter, `summarize it`, Enter), with `@probe-ag` before them, and a launch that reads the `@probe-ag` and `@archive` lists whole.
    - Observed: yes, every row with an absolute path depends on the run directory. Form A reproduces the committed agent-mentions rows. `@shared` gives the run directory itself on row 33 in forms B and C, and `@no-desc` adds the run directory and the folders that lead to the loaded agent files. `@agent` shows the same five rows in every form, because the agents rank above the paths, but the last entry of its 15-entry list differs.
    - Observed: `@probe-ag` lists the agent file's absolute path at row 35, after both resources, in form A. The committed fixture had it at row 33, above them, in run directories named `run-agentres-<n>`. Forms B and C put the run directory at row 33 and the absolute path sixth.
    - Observed: `@archive` offers only the resource in form A. In forms B and C, it offers the run directory first, then the resource and four folders or files below the run directory. Down then selects `{runDir}\`, Enter inserts it, and the submission becomes a folder mention: `⎿  Listed directory ..\`, a Bash `ls` call and no `resources/read`.
    - Observed: rows without an absolute path, the agent and resource rows, the description columns (52 and 36), the typed agent mention and its request agreed in all six runs. Forms B and C agreed with each other after the normalizations.
    - Observed: the merged list shows at most 15 rows. `@agent` holds 15 while more files match, such as `.claude\agents\shared-agent.md`.
    - Correction (verification `19920cd3-86f3-469e-bf16-31519860ba15` of `8ad1c74`, run `km1`): form A's condition covers every folder down to the folders that hold the loaded agent files, not only the folders down to the workspace. Under that verification's label folder, which holds `probe` and a later `-`, `{workspace}\.claude\agents\` matched `@probe-ag` with the `a` of `.claude` and the `g` of `agents`, and was listed. `runDirForms.A` of both fixtures now states the condition that way.
    - Fixture: both fixtures now carry `evidenceId` `17180a8e-…`, `runDirForms`, `pathDependence` and `staticReading`. Rows that differ between forms are `pathDependentRows`, given per form and not compared across forms; so are `drawnCursorByForm`, `selectedByForm`, `mockRequestsByForm` and `serverMethodsByForm`. `{labelDir}` is defined. Each case gains a launch with the whole lists and an exit step.
    - Negative path: no measured launch opened a proxy connection; the agent and resource lists were dismissed with Esc without a change.
34. **The warm-up launch and the marketplace record.** [warmup-marketplace-record-120x40](../../../fixtures/discovery/warmup-marketplace-record-120x40.json), evidence `43c5b924-c44d-453c-b6a5-bc19eee4b0ef` (`mk-<repository>-<variant>-<n>`), and for the `late` and `early` variants of the correction round `6f5815a0-889b-4893-b896-d60a936e710e` (same run names). The precondition is now part of the warm-up condition in the nine fixtures that use launch 1 as a warm-up (entries 13, 23 and 26-32).
    - Mode: interactive, fullscreen, 120x40, seeded onboarding, mock provider; git on `PATH`. `GIT_SSH_COMMAND` names a stub (Git for Windows' `sh` running a one-line script) that logs its arguments in the run directory and exits 255.
    - Preconditions: the repositories of [mention-list-git-commits-120x40](../../../fixtures/discovery/mention-list-git-commits-120x40.json) (`gitc`) and [git-subfolder-and-worktree-120x40](../../../fixtures/discovery/git-subfolder-and-worktree-120x40.json) (`sub`), two runs of each variant:
      - quiet: launch 1 is the composer, 8 s idle, Ctrl+C twice;
      - load: as quiet, with 16 busy-loop processes, one per logical processor, keeping CPU use at 100% through launch 1;
      - short (`43c5b924-…`) and late (`6f5815a0-…`): the composer, 0.3 s idle, a file snapshot, then Ctrl+C twice; the snapshot delays the Ctrl+C;
      - early (`6f5815a0-…`): the composer, then Ctrl+C twice 0.3 s after its first frame, with no snapshot in between;
      - none: no launch 1.

      A load monitor sampled CPU use and counted pseudo-console harness processes. Other probe nodes ran at the same time (2-8 such processes in `43c5b924-…`, 1-3 in `6f5815a0-…`).
    - Invocation: launch 1 as the variant says, then launch 2 with the committed fixture's steps.
    - Observed: every launch 1 of the quiet, load, short and late variants made the whole attempt:
      1. `CONNECT downloads.claude.ai:443`, refused;
      2. `CONNECT github.com:443`, refused;
      3. two SSH commands to the stub: `-G -o SendEnv=GIT_PROTOCOL git@github.com`, then `git@github.com git-upload-pack 'anthropics/claude-plugins-official.git'`.

      `.claude.json` then recorded fail reason `unknown`, retry count 1 and a next retry 7,200,000 ms after the attempt.
    - Observed, timing (watcher clock, from the composer's first frame):
      - quiet: the record came 0.63-0.79 s (632-793 ms) after the first frame, against Ctrl+C at 8446-8467 ms;
      - load: 5.3-8.6 s, against Ctrl+C at 8.5-9.0 s. Every load run recorded before Ctrl+C, with 0.44, 0.91, 1.62 and 3.22 s to spare;
      - short: 591-733 ms, against Ctrl+C at 1304-1531 ms;
      - late: 617-724 ms, against Ctrl+C at 949-1441 ms (`6f5815a0-…`).
    - Observed: in the 16 runs whose launch 1 recorded the attempt (quiet, load and short of `43c5b924-…`, late of `6f5815a0-…`), launch 2 opened no proxy connection and ran no SSH command. In all 24 runs launch 2's rows, selections and drawn cursors matched the committed fixture (`check2.py`: 0 differences in every run).
    - Observed, none: launch 2 made the attempt itself: the same two CONNECTs and two SSH commands, with the record at 0.62-2.24 s. It also added `plugins/marketplaces/` to the profile and a `claude` folder to temp. Its rows, selections and drawn cursors still matched. So the fixtures' empty `proxyEvents` depend on launch 1's record; their screens do not.
    - Timed rule: launch 1 records the attempt only if its Ctrl+C comes after the record.
      - The wave 7 fixture gave the short case's record and launch 2's empty `proxyEvents` as fixed values. The verification `19920cd3-86f3-469e-bf16-31519860ba15` of `8ad1c74` sent launch 1's Ctrl+C 316-318 ms after the first frame: launch 1 made both CONNECTs (in `gitc` also both SSH commands) and exited without a record, and launch 2 made the attempt itself.
      - Measured again in `6f5815a0-…`, two runs per repository and variant. `late` repeats the short steps; its compared values equal the short case's. In `early` the Ctrl+C came at 342-384 ms, and launch 1 exited with no `officialMarketplace*` key in `.claude.json`. It made both CONNECTs before it exited in all four runs; `mk-sub-early-1` also ran the stub's `-G` query, and the other three ran no SSH command. Launch 2 made the attempt itself: both CONNECTs, both SSH commands, and the record at 629-691 ms, as in `none`.
      - The fixture replaces the short case with `late` and `early` cases, each with its own `evidenceId`, and states the rule as `timedRule`. Launch 1's proxy events and SSH commands in `early` depend on the timing; they are given per run and not compared.
    - Static reading: the auto-install is skipped when the record says installed, `policy_blocked` or 10 or more attempts, or when the next retry time is still in the future. `CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL` records `policy_blocked`. Each failure n sets the next retry 3,600,000 ms × 2^n later, at most 7 days.
    - Finding, probe discipline: with git on `PATH`, the clone falls back to SSH after the refused HTTPS clone, and SSH does not use `HTTPS_PROXY`. Earlier git runs had no SSH stub: entry 16's git case, entries 26-28 and 30, and R2. In those runs git's own ssh ran toward `github.com`, and whether it connected is unverified. Their captures were not touched.
    - Negative path: launch 1 under load in a workspace without git, where the attempt is a single refused CONNECT that records `git_unavailable`, was not measured. Neither was a Ctrl+C between launch 1's last SSH command and the record.
35. **80x24 in a repository with commits, and the classic renderer's panels and submissions.** [mention-list-git-commits-80x24](../../../fixtures/discovery/mention-list-git-commits-80x24.json) (`g80-1`, `g80-2`) and [classic-renderer-panels-80x24](../../../fixtures/discovery/classic-renderer-panels-80x24.json) (`c80p-1`, `c80p-2`), evidence `43c5b924-…`.
    - Mode: interactive, 80x24 from launch 1 on, seeded onboarding, mock provider. The git case uses the fullscreen renderer, with git on `PATH` and the SSH stub. The classic case uses the classic renderer (`tui: "default"`) without git.
    - Preconditions: the git case uses entry 26's repository with two commits. The classic case uses entry 16's workspace outside git.
    - Invocation, git: launch 2 repeats entry 26's steps: `@`, Down ×14, Esc; `@sec`; `@app`, Down ×3, Tab; `@src`, Down, Tab, Esc.
    - Invocation, classic launch 2: `/help`, Enter, Right, Right, Esc; then `/model`, Enter, Esc.
    - Invocation, classic launch 3: `look at @README.md please`, Enter; then `thanks`, Enter.
    - Observed, git: the list window is rows 15-19, above the rule on row 20, the composer on row 21 and the footer on row 23. Its entries, their order, the selection and what Tab inserts equal entry 26 row for row, shifted from rows 31-39:
      - the bare `@` shows `.git\`, `.gitignore`, `docs\`, `notes.txt` and `README.md`, and Down visits the 13 entries;
      - `@sec` offers nothing;
      - Tab on `@app` gives `@src/app` and keeps the list open;
      - Tab on the selected `src\` gives `@src\` and closes the list.

      No request and no proxy event.
    - Observed, classic `/help`: the help panel opens below the command line on the main screen. The screen scrolls so that the panel ends on row 22, and the header's first rows leave it. The General tab wraps the shortcut table into three columns. The tab name is shown inverse, not as a drawn cursor.
    - Observed, help tabs:
      - Right shows Commands: a `⌕ type to search` row, then the commands with descriptions at column 32, cut to end at cell 77 with `…`, and `↓ 66 more`. The hint reads `↓ to navigate · ←/→ to switch · Esc to close`.
      - Right again shows Custom commands: `No custom commands yet` and `Add a command as a SKILL.md file in .claude/skills/<name>/`. The panel is shorter, so the header returns to the top.
      - Esc prints `⎿  Help dialog dismissed`.
    - Observed, classic `/model`: the menu lists eight matches on rows 11-21, with the descriptions of `/update-config`, `/loop` and `/status` wrapped onto a second row at column 32. Enter opens `Select model` with the line `Your pick is the default for new sessions. For other models, use --model.`, five models on rows 8-18 (not copied), `◐ Medium effort (default) ←/→ to adjust`, and the hint `↑/↓ to navigate · s to use this session only · Enter to save · Esc to cancel`. Esc prints `⎿  Kept model as {activeModelLabel} (default)`.
    - Observed, classic submissions: the transcript grows on the main screen above the composer. The first submission shows the prompt, `⎿  Read README.md (3 lines)`, `● ok` and the completion line; the second shows `thanks` and `● ok`. Each submission sent a naming request and its turn within milliseconds, and they reached the mock in either order (`mockRequestOrder`). Both naming requests carry the first prompt as the session text. After exit, the main screen keeps the transcript and the resume line.
    - Negative path: Esc on the help panel and on the picker changes nothing but the transcript line. No proxy event in either measured launch.
36. **Menu keys.** [menu-keys-120x40](../../../fixtures/discovery/menu-keys-120x40.json) and [menu-keys-80x24](../../../fixtures/discovery/menu-keys-80x24.json), evidence `58b2db97-a7b8-4563-a674-0e0b96ce9fe3` (`k120-1`, `k120-2`, `k80-1`, `k80-2`, launch 2), the correction round's re-measurement. The first measurement, `3278d8a6-d4ff-4ca5-8a4d-d602692c543d` (same run names), agrees on every listed value and is the fixtures' `earlierEvidence`.
    - Mode: interactive, fullscreen, seeded onboarding, mock provider, no git; 120x40 and 80x24 from launch 1 on.
    - Preconditions: a workspace with `README.md`, `notes.txt`, `alpha.txt`, `alpine/one.txt` and `docs/guide.md`; no contributions.
    - Invocation:
      - `/he`, then Down and Tab; again `/he`, Down and Enter, then Esc;
      - `/he`, then Up, Down, Up, Up;
      - `/`, then PageDown, PageDown, PageUp, Down, PageUp, Esc and Esc; `he` 3.9 s later;
      - `/he`, then Backspace ×3; `hello`, Home, `/`, Backspace;
      - `hello /`, then `sim` and Tab.

      A query marked `afterDraft` starts from an empty composer: the driver pressed End, then Backspace two more times than the draft's length. In `3278d8a6-…` it pressed End only before the `b7` and `s4` clears here and the `x6` and `m6` clears of entry 37. Backspace alone leaves the text right of the cursor where the cursor is inside the draft, as after Home (verification `19920cd3-…`).
    - Observed: Tab on the highlighted `/theme` inserts `/theme ` and closes the menu; nothing runs. Enter on it runs `/theme`, opening the theme picker. Esc closes the picker, adds nothing to the transcript and leaves the draft empty.
    - Observed: Up on the first match wraps to the last (`/team-onboarding`), and Down on the last wraps to the first.
    - Observed: PageDown and PageUp move neither the selection nor the window.
    - Observed: Esc in the unfiltered menu closes it and keeps `/`, with no hint. A second Esc 1.4 s later draws `esc again to clear` and erases it before the reading: row 35, cells 100-117, at 120x40; row 19, cells 60-77, at 80x24. The draft stays, and `he` typed 3.9 s later reopens the menu for `/he`.
    - Observed: Backspace on `/he` filters for `/h`, then shows the unfiltered menu for `/`, then deletes the `/` and closes the menu.
    - Observed: `/` typed at the start of `hello` gives `/hello` and the row `No commands match "/hello"`, and Backspace removes both.
    - Observed: a `/` after text opens nothing. `hello /sim` offers only the bundled `/simplify`, unselected; Tab makes `hello /simplify `.
    - Observed: the 80x24 rows equal the 120x40 ones, shifted to the window at rows 15-19, with the 80-column wrapping of entry 20.
    - Static reading: the Autocomplete keybinding context binds Tab, Esc, Up and Down. Enter belongs to the prompt. PageUp and PageDown are bound only in the Scroll context.
    - Negative path: no request. The launch writes only `history.jsonl`, for `/theme`, and `.claude.json`'s exit write after the Ctrl+C; the 80x24 fixture lists the exit write, and the 120x40 fixture leaves `.claude.json` out by its normalization.
37. **@ list keys.** [mention-keys-120x40](../../../fixtures/discovery/mention-keys-120x40.json) and [mention-keys-80x24](../../../fixtures/discovery/mention-keys-80x24.json), evidence `58b2db97-…` at 120x40 and `48cf3cee-9df3-475a-a62b-b6adf3b0b202` at 80x24 (launch 3 of the same run names). At 80x24, `58b2db97-…` and the first measurement `3278d8a6-…` agree and are the fixture's `earlierEvidence`; at 120x40, `3278d8a6-…` agrees.
    - Mode and preconditions: as entry 36, and so are the draft clears (End, then Backspace; the `x6` and `m6` clears follow a cursor inside the draft).
    - Invocation:
      - `@alp` five times, ended by: Down then Tab; Down ×2 then Tab; Down then Enter; Down ×2 then Enter; Tab alone;
      - `@alp`, then Up, Up, Down, Down;
      - `look at @READ`, then Left, Left, Esc and `X`;
      - `look at @no`, then Backspace ×3;
      - `look at  please`, then Left ×7 and `@READ`, Down, Enter;
      - `@READ`, then Enter.
    - Observed: `@alp` offers `alpine\`, `alpha.txt` and `alpine\one.txt`, with nothing selected.
    - Observed: on the folder, Tab and Enter both insert `@alpine\` with no trailing space and close the list. On the file, both insert `@alpha.txt ` with a space. With nothing selected, Tab inserts the first suggestion. Enter on a suggestion never submits.
    - Observed: with nothing selected, Up selects the last suggestion; Down on the last wraps to the first.
    - Observed: the list stays while Left moves inside the query. Esc closes it, keeps the draft and the cursor, and draws no hint. `X` goes in at the cursor (`@REXAD`, no suggestion).
    - Observed: Backspace on `@no` gives `@n`, which offers `notes.txt` and the built-in agents. The next gives `@`, the workspace's top level. The third deletes the `@` and closes the list.
    - Observed: an `@` typed mid-draft lists for the word at the cursor. Enter inserts `README.md ` there and keeps the rest, leaving two spaces before `please`.
    - Observed: Enter on `@READ` with nothing selected submits `@READ` as typed. One request, holding the attribution reminder and `@READ` with nothing attached, and no naming request.
    - Observed: the 80x24 rows equal the 120x40 ones in the window at rows 15-19.
    - Negative path: no proxy event. After the Ctrl+C the launch writes `.claude.json` (the exit write) and its session transcript once more; the 80x24 fixture lists both in the exit step and in the launch's files.
38. **Contributed command clashes, invalid front matter and subfolders.** [contributed-commands-120x40](../../../fixtures/discovery/contributed-commands-120x40.json) and [contributed-commands-80x24](../../../fixtures/discovery/contributed-commands-80x24.json): evidence `3278d8a6-…` (`c120-1`, `c120-2`) at 120x40, and `48cf3cee-…` (`c80-1`, `c80-2`) at 80x24, whose earlier measurements (`c80-1` and `c80-2` of `58b2db97-…` and of `3278d8a6-…`) agree.
    - Mode: as entry 36, with a workspace holding only `README.md`.
    - Preconditions: the profile holds:
      - user commands `help.md`, `simplify.md` and `probe-dup.md`, and the user skill `skills/probe-dup/SKILL.md`;
      - `bad-front.md` (`description: [unclosed`) and `bad-quote.md` (`description: "unterminated quote`);
      - `team/deploy-x.md` and `team/nested/leaf.md`;
      - `probe-command-with-a-long-name.md` (30 characters), and `long-desc.md` with a long description.
    - Invocation:
      - launch 2: `/` with Down ×91, then Esc; `/hel`; `/simp`; `/probe-d` with Tab; `/bad` with Tab; `/team` with Down and Tab; `/leaf`; `/long`;
      - launches 3-5: `/help`, `/simplify` and `/probe-dup`, each typed and run with Enter.
    - Observed: the menu has 87 entries with 86 names, since `/help` is listed twice (the built-in command and the user's); the 87th Down returns to `/add-dir` (`selectedNames`). The built-in commands come first, then the user's commands and skills sorted by name, each description followed by `(user)`, then the bundled skills.
    - Observed, clashes:
      - the bundled `/simplify` is gone, replaced by the user's;
      - the built-in `/help` stays beside the user's. `/hel` lists both, the user's first and selected, and running `/help` runs the user's prompt command (no help panel opens);
      - the user command and the user skill `probe-dup` make one entry, with the skill's description, and running it runs the skill (`Base directory for this skill: …`).
    - Observed, front matter: `[unclosed` is read as the text `[unclosed`. The unterminated quote does not parse, so `/bad-quote`'s description is the body's first line. Tab on `/bad-front` shows the hint `<x>` after `/bad-front `.
    - Observed, subfolders: `commands/team/deploy-x.md` is `/team:deploy-x` and `commands/team/nested/leaf.md` is `/team:nested:leaf`. `/leaf` finds the latter.
    - Observed, description column:
      - at 120x40, the 30-character name moves the whole menu's description column from 32 to 38;
      - at 80x24 the column is 36, and that name is cut from the left to `…robe-command-with-a-long-name` (30 cells). Descriptions wrap at a word boundary onto a second row at the same column, or are cut with `…`.
    - Static reading: a command's name is its path below `commands/`, with `:` between folders. When the YAML parse fails, values holding a YAML indicator are quoted and the parse is retried. Otherwise the file loads with empty front matter.
    - Negative path: each run sends the naming request and the turn. No proxy event. At 80x24 every measured launch (2-5) ends with `.claude.json`'s exit write, and launches 3-5, which have a session transcript, write it once more after the Ctrl+C. The fixture lists these writes in each launch's exit step and files. At 120x40 the normalization leaves `.claude.json` out.
39. **Menu and @ list at 70x24, 60x20 and 40x20.** [menu-and-mention-list-70x24](../../../fixtures/discovery/menu-and-mention-list-70x24.json), [-60x20](../../../fixtures/discovery/menu-and-mention-list-60x20.json) and [-40x20](../../../fixtures/discovery/menu-and-mention-list-40x20.json), evidence `886615d9-242a-4738-98b3-9cc071c25ed0` (`n70-1`, `n70-2`, `n60-1`, `n60-2`, `n40-1`, `n40-2`).
    - Mode: interactive, fullscreen, seeded onboarding, no git; each size from launch 1 on.
    - Preconditions: the workspace of entry 36.
    - Invocation:
      - `/`, then Up, Down, Down ×79 and Esc;
      - `/he`, then Down ×10 and Tab;
      - `@`, then Down ×12 and Esc;
      - `@alp`, then Down ×5 and Tab.
    - Observed, every size: the window has five rows directly above the composer's top rule. That is rows 15-19 at 70x24 and rows 11-15 at 60x20 and 40x20, with the composer on row 21 or 17 and the footer on the last row. The menu holds the 79 entries of 120x40, and the 79th Down returns to the first.
    - Observed, menu layout: a description that does not fit wraps at a word boundary onto a second row at its column, and one needing more than two rows is cut to end at cell width−3 with `…`.
      - 70x24: descriptions start at column 32, as at 80x24; no name is cut.
      - 60x20: column 28. `/fewer-permission-prompts` is cut from the left to `…er-permission-prompts` (22 cells).
      - 40x20: column 20. Nine names are cut from the left to 14 cells, among them `…to-mode-setup` and `…low-authoring`. The dynamic workflow `/deep-research` is cut to 12 cells (`…ep-research`), and its `[dynamic workflow]` description starts at column 18, with only `…` on its second row.
      - At every width, `/deep-research`'s second row starts after the `[dynamic workflow] ` tag, not at the description column.
    - Observed, @ list: the file rows keep the 120x40 form. A built-in agent's description starts at column 34 at 70x24, 33 at 60x20 and 25 at 40x20, or three cells after ` (agent)` when the name reaches past that. It is cut to end at cell width−3; all 60 agent rows of each size's two runs follow this rule.
    - Observed, keys: Tab completes `/help ` with the hint `[command]`. Down ×5 on `@alp` wraps and selects `alpha.txt`, and Tab inserts `@alpha.txt `. Esc closes the menu or the list and keeps the draft, without a hint.
    - Not described: the header. At 40 columns it shows the product, model and billing on separate rows, and a cut workspace path, which depends on the run directory.
    - Negative path: no request and no proxy event. No file change is listed; the only changes are the session files and the temporary directory's file-watch probe, both timed effects.
40. **Menu window, description column and long labels.** [menu-window-and-long-names-120x40](../../../fixtures/discovery/menu-window-and-long-names-120x40.json) and [-80x24](../../../fixtures/discovery/menu-window-and-long-names-80x24.json), evidence `c2f96453-4693-4139-b164-752fab9c2dde` (`win120-1`, `win120-2`, `win80-1`, `win80-2`), first measured in `a0920dbf-753d-4c1a-88e9-9ffa6f41bf00` (runs with the same labels; [correction round](#probe-conditions-for-the-wave-8-correction-round)).
    - Mode: interactive, default (fullscreen) renderer, seeded onboarding, mock provider, no git; 120x40 or 80x24 from launch 1 on.
    - Preconditions: the workspace of entry 36. The profile's `commands/` holds `probe-command-with-a-long-name.md` (a 30-character name) from launch 1 on; `probe-command-whose-name-runs-past-the-held-column.md` (50 characters) is added before launch 3.
    - Invocation: in launches 2 and 3, `/`, then Up, Down, and Down once per entry plus once (81 and 82 presses), then Esc; then `/probe` and `/he`, and in launch 3 `/whose` between them.
    - Observed, window: five rows above the composer's top rule. When an entry is selected, up to two rows of the entries above it are kept (an entry that does not fit whole is left out), the window is filled downward with whole entries, and then filled from above while rows remain. At 120x40 the window holds three or more rows above the selection at 7 positions in launch 2 (among them `/bug`, `/subtask` and the last entry after Up), and at 10 in launch 3; at 80x24, at 14 in each launch. The fixture's `windowModel` reproduces the selection and the window at every position of both walks in all four runs of each evidence (84 readings per walk in launch 2, 85 in launch 3). Its first loop adds the rows it keeps above the selection to B; the text first committed (`712e701`) left that out and, read literally, gave wrong windows (wave 8 correction round).
    - Observed, column: descriptions start at 4 + the longest name (with its `/`) + 3, held at two fifths of the width plus 4 when that is smaller. At 120x40 that is 38 with the 30-character name and 52 (held) with the 50-character one; at 80x24 it is 36 (held) in both launches.
    - Observed, labels: a label longer than the column less 6 is cut from its start, `…` followed by the end of the name: at 120x40 the 50-character name shows as `…-command-whose-name-runs-past-the-held-column` (46 cells), and at 80x24 both names are cut to 30 cells (`…robe-command-with-a-long-name`, `…ame-runs-past-the-held-column`).
    - Observed, list: the user commands sit after the built-in commands, sorted by name (the 50-character name first); an entry's rows are the same wherever it is drawn (`entries`). A narrower column wraps more descriptions: 4 and 8 entries take two rows at 120x40 in launches 2 and 3, 42 and 43 at 80x24. `/whose` offers the 50-character command, then `/doctor`; `/he` lists it second, after `/help`.
    - Static reading: the suggestion list gives the overlay list five rows and passes every entry's height to the window loop of `windowModel`. The name column is the widest label + 5 when that is at most floor(0.4 × columns), otherwise floor(0.4 × columns) + 2, and the list's padding puts the description 2 cells after it. A label wider than the column less 4 is cut from its start when it holds `/` or `\`.
    - Negative path: no request, no proxy event and no file change apart from the timed session files and file-watch probe.
41. **The no-match row, and filters with nothing selected.** [no-match-row-and-unled-filters-120x40](../../../fixtures/discovery/no-match-row-and-unled-filters-120x40.json) and [no-match-row-and-unled-filters-classic-120x40](../../../fixtures/discovery/no-match-row-and-unled-filters-classic-120x40.json), evidence `cc10048e-9c91-40ed-97b7-9f74f472ee06` (`nmfs-1`, `nmfs-2`, `nmcl-1`, `nmcl-2`).
    - Mode: interactive at 120x40, the default (fullscreen) renderer or the classic one (`settings.json` `tui` `"default"`), seeded onboarding, mock provider, no git.
    - Preconditions: the workspace of entry 36; no contributions.
    - Invocation, launch 2: `/zzq`, Esc, a reading 1500 ms later, Esc, another reading; `/zzq` and Esc Esc (150 ms apart); `/he`, Esc, `q`, Esc; `/zzq` and Enter.
    - Invocation, launch 3: `/setup`, `/mode-s`, `/onb`, `/mark`, `/pl`, `/cont`, `/res`, `/bg`, `/cfg` and `/stat`, each with Down, then Up; `/hepl`, `/renderer`, `/modle` and `/stickrs`, each with Up Up, then again with Down Down, then again with Tab; Enter on `/hepl`, `/renderer` and `/cnfg`.
    - Observed, no-match row: Esc changes nothing; the row and the draft stay, also after a second Esc 1500 ms later. Esc Esc clears the draft and the row. `/he` then Esc closes the menu and keeps `/he`; `q` gives `/heq` and the no-match row, where Esc again changes nothing. Down on the no-match row (`/cfg`) changes nothing, and Up recalls the newest history line (`/zzq`, from launch 2) under `─── History 1/1 ───`. Enter submits the draft: `∷ Unknown command: /zzq`.
    - Observed, filters that lead: each of the nine selects its first match (`/terminal-setup`, `/auto-mode-setup`, `/team-onboarding`, `/plugin (marketplace)`, `/plan`, `/context`, `/resume`, `/background (bg)`, `/status`). Down selects the second entry and Up the first again; with one entry both keep it.
    - Observed, filters with nothing selected: `/hepl` lists `/help`, `/renderer` lists `/tui`, `/modle` lists `/auto-mode-setup` and `/model`, `/stickrs` lists `/stickers`. Up from no selection selects the last entry and a second Up the one before it; Down selects the first and a second Down the next; both wrap. Tab completes the first entry with a space after it: `/help ` with the hint `[command]`, `/tui ` with the hint `[classic|fullscreen]` and its two argument rows, `/auto-mode-setup `, `/stickers `. Enter submits the draft as typed: `∷ Unknown command: /hepl. Did you mean /help?`, `∷ Unknown command: /renderer`, `∷ Unknown command: /cnfg. Did you mean /config?`.
    - Observed, renderers: the two renderers agree on every selection, draft and notice. The fullscreen list sits above the composer; the classic list and no-match row sit below the composer's lower rule in place of the status row, which returns when the list closes, and the composer moves down as notices are added above it.
    - Static reading: Up from no selection or from the first entry selects the last; Down from no selection or from the last selects the first. Tab with no selection completes the first entry. Enter with no selection runs the first match only when the leading rule would have selected it; otherwise the draft is submitted. The autocomplete keys (Up, Down, Tab, Esc) are active only while entries are listed or an inline suggestion shows, so on the no-match row they go to the composer.
    - Negative path: no request and no proxy event. `history.jsonl` gets `/zzq` once in launch 2 (from Esc Esc; the later Enter on `/zzq` repeats it and adds nothing, see entry 42) and `/hepl`, `/renderer` and `/cnfg` in launch 3; the session transcript is written. Tab and Up on a list write nothing.
42. **No menu, near misses, and repeated history lines.** [slash-near-miss-and-history-120x40](../../../fixtures/discovery/slash-near-miss-and-history-120x40.json), evidence `cc10048e-…` (`snh-1`, `snh-2`).
    - Mode: interactive at 120x40, default (fullscreen) renderer, seeded onboarding, mock provider, no git.
    - Preconditions: the workspace of entry 36; no contributions.
    - Invocation, launch 2: `//dep`, `/d/dep`, `/dep/x`, `/dep!`, `/dep.`, `/de_p`, `/a:b`, `/x/y`, `/dé`, `/he lp`, `/he ` (with a trailing space), `/-x` and `/1`, each read and cleared; then `//dep` and Enter.
    - Invocation, launch 3: Enter on `/hepl`, `/modle`, `/settngs`, `/bgg`, `/memroy`, `/cot`, `/exitt`, `/qt`, `/zzzz-plain`, `/x foo`, `/hlp me now`, `/teme`, `/stickrs`, `/dploy x`, `/helpp extra words` and `/zq wwwww`; then `/helx`, `/hlep` and `/clera`, each with Esc before Enter.
    - Invocation, launch 4: `note one` and Esc Esc, twice; `/zq1` and Enter; `note one` and Esc Esc; `/zq1` and Enter, twice; `/zq1 arg` and Enter, twice; `/zq1` and Esc Esc Esc, twice.
    - Observed, no menu: `//dep`, `/d/dep`, `/dep/x`, `/dep!`, `/x/y`, `/dé` and `/he lp` open no menu and no no-match row. `/dep.` draws `No commands match "/dep."`. `/de_p`, `/a:b`, `/-x` and `/1` list fuzzy matches with nothing selected. `/he ` keeps the `/he` menu with `/help` selected. Enter on `//dep` sends it as a prompt: `❯ //dep`, `● ok` and the completion line, and one request whose user text is `//dep`.
    - Observed, near misses: `∷ Unknown command: /<name>. Did you mean /<suggestion>?`, or `∷ Unknown command: /<name>` with none. `/hepl`, `/hlep`, `/helx` and `/helpp` give `/help`; `/modle` `/model`; `/settngs` `/settings` (an alias); `/bgg` `/bg` (an alias); `/memroy` `/memory`; `/cot` `/cost` (an alias); `/exitt` `/exit`; `/qt` `/btw`; `/x` and `/zq` `/cd`; `/teme` `/theme`; `/stickrs` `/stickers`; `/clera` `/clear`. `/zzzz-plain` and `/dploy` get none. Arguments add `∷ Args from unknown skill: <arguments>` on the next notice row (`foo`, `me now`, `x`, `extra words`, `wwwww`). Esc first does not change what Enter does: on a list with nothing selected (`/helx`, `/clera`) it closes the list and keeps the draft; on the no-match row (`/hlep`) it changes nothing.
    - Observed, history: each submitted prompt or command adds a line, and so does a draft cleared with Esc Esc. A line equal to the previous one is not written: launch 4's ten actions leave six lines, `note one`, `/zq1`, `note one`, `/zq1`, `/zq1 arg`, `/zq1`. Esc Esc Esc writes the draft as Esc Esc does.
    - Static reading: the menu opens when the draft starts with `/` and its first word holds only letters, digits, `.`, `:`, `-` and `_`; a draft with a space that it does not end with gives no list. The no-match row needs the same first-word test. The suggestion is the first name or alias, in the registry's order, at the smallest edit distance of at most 2 (a transposition counts 1), from non-hidden commands; names in the notices are cut at 200 characters. A history line is skipped when the previous line has the same display text, project and session and neither carries pasted content.
    - Negative path: no request for an unknown command and no proxy event; only `//dep` reaches the mock. Files: `history.jsonl` and the session transcript, plus the project's `memory/` folder in launch 2.
43. **The transcript under an open list, and overflow.** [transcript-under-open-list-120x40](../../../fixtures/discovery/transcript-under-open-list-120x40.json), evidence `cc10048e-…` (`ov-1`, `ov-2`).
    - Mode: interactive at 120x40, default (fullscreen) renderer, seeded onboarding, mock provider, no git.
    - Preconditions: the workspace of entry 36; no contributions.
    - Invocation: `/nosuchthing1` to `/nosuchthing6`, each with Enter; then `/` with Down, Down, Up and Esc; `@` with Down, Down and Esc; `/he` and Esc; `/zqq` and Esc; each draft cleared. The same after 9, 12 and 20 unknown commands.
    - Observed, transcript: each unknown command adds a notice and a blank row below the header (rows 1-3). From the 16th the transcript scrolls so that the newest notice stays on row 34, above a blank row and the composer's upper rule (row 36): after 16 the header's first row has left, from 17 rows 0-1 are blank, and after 20 notices 4-20 sit on rows 2-34.
    - Observed, under a list: the five-row list (rows 31-35) and a blank row above it are drawn over the transcript, which does not move. After 20 notices the `/` menu, the `@` list and the `/he` menu hide notices 18-20 (rows 30, 32 and 34) until Esc closes them, and the no-match row (rows 34-35) hides notice 20. After 6, 9 and 12 notices the transcript ends above row 30 and nothing is hidden.
    - Observed, keys: the same in every round. The `@` list opens with nothing selected, and Down selects `+ alpha.txt`, then `+ alpine\`. Esc closes the `/` menu, the `@` list and the `/he` menu and keeps the draft; on the no-match row it changes nothing.
    - Static reading: the fullscreen layout holds the transcript in a scroll viewport with the composer in a bottom slot. Where the list is placed against that viewport was not traced, so the overlay is observed only.
    - Negative path: no request and no proxy event; `history.jsonl` holds the 20 unknown commands in order, and the session transcript is written.
44. **Argument hints, aliases and the order of tied matches.** [argument-hints-and-tie-order-120x40](../../../fixtures/discovery/argument-hints-and-tie-order-120x40.json) and [filter-tie-order-classic-120x40](../../../fixtures/discovery/filter-tie-order-classic-120x40.json), evidence `1ca81cb8-f3e9-4886-a334-a3dd9ed7ddf8` (`hints-1`, `hints-2`, `ties-1`, `ties-2`, `tiew-1`, `tiew-2`).
    - Mode: interactive at 120x40, seeded onboarding, mock provider, no git; the default (fullscreen) renderer for `hints`, the classic one (`settings.json` `tui` `"default"`) for `ties` and `tiew`.
    - Preconditions: the workspace of entry 36; no contributions.
    - Invocation, `hints` launch 2: each of the 62 built-in commands, 19 aliases and 17 bundled skills typed as `/name ` (with a space), read and cleared; then the 19 aliases and the prefixes `/rese`, `/qu`, `/sett`, `/pee`, `/chec`, `/allowed`, `/bash`, `/marke`, `/cos` and `/che`, each read, then Tab, read and cleared.
    - Invocation, `hints` launch 3 and `ties` launch 2: 50 two-letter and 10 three-letter filters (`/to`, `/co`, `/re` … `/res`, `/rel`), each read and cleared. `tiew` launch 2: the ten filters whose classic list shows `↓ n more`, each walked with Down once per match, then Esc.
    - Observed, hints: `/name ` draws the hint one cell after the drawn cursor, which stays after the space. 29 of the 62 built-ins have a hint, among them `/add-dir <path>`, `/clear [name]`, `/compact <optional custom summarization instructions>`, `/effort [low|medium|high|xhigh|max|auto|ultracode [on|off]]`, `/goal [<condition> | clear]`, `/mcp [reconnect|enable|disable (<server>|all)]` and `/resume [session ID or search term]`; the other 33, `/plugin` and `/theme` among them, draw none (`hintsByName`). An alias draws its command's hint (`/reset  [name]`, `/settings  [key=value]`, `/continue  [session ID or search term]`). Six bundled skills draw a hint, which the fixture gives as a placeholder.
    - Observed, argument rows: `/color` (red to purple in the window), `/config` and `/settings` (setting keys with `true | false`), `/effort` (low, medium, high, xhigh), `/mcp` (reconnect, enable, disable), `/model` (default, opus, fable, sonnet, haiku, with prices), `/plugin`, `/plugins` and `/marketplace` (list, enable, disable, install, uninstall), `/tui` (classic, fullscreen) and the bundled `/claude-api` (five rows) list argument rows in the list's place, bottom-aligned, with nothing selected.
    - Observed, aliases: an alias typed in full selects the entry that shows it (`/clear (reset)`, `/usage (cost)`, `…rmissions (allowed-tools)` cut from its start, and so on for all 19), and Tab writes the alias, a space and its command's hint, never the command's name. A prefix led by an alias does the same: `/rese` gives `/reset `, `/cos` `/cost `, `/marke` `/marketplace `; `/chec` and `/che` are led by the bundled `/doctor (checkup)` and give `/checkup ` with `/doctor`'s hint.
    - Observed, filters: a filter selects its first entry when it starts that entry's name or alias, or a part of one after a `-` (`/ag` selects `/list-agents`, `/on` `/team-onboarding`); `/to`, `/ca`, `/ar`, `/ac`, `/ti`, `/ed`, `/ri`, `/em`, `/ses` and `/rep` select nothing. An alias that starts the filter leads and is shown (`/un` `/rewind (undo)`, `/pr` the bundled `/loop (proactive)`, `/ch` `/doctor (checkup)` before `/rewind (checkpoint)`, `/re` lists `/clear (reset)` and the bundled `/code-review (review)` after the seven names that start with `re`). The default renderer's five-row window holds the first entries of the classic list in the same order for all 60 filters, once `/scroll-speed`, which the classic renderer does not list, is left out (`/pe`, `/ed`).
    - Observed, tie order: the ten longer classic lists were walked whole, with the same order in both runs: `/to` 27 entries, `/co` 36, `/re` 29, `/cl` 27, `/in` 29, `/ch` 21, `/th` 39, `/on` 22, `/se` 40, `/the` 33 (`entriesInOrder`). `/to` lists 15 fuzzy name matches (`/auto-mode-setup`, `/autocompact`, `/doctor`, `/run-skill-generator`, `/permissions` …), then `/cd`, `/output-style`, `/copy`, `/background`, `/fast`, `/focus`, `/mobile`, `/feedback`, `/hooks`, `/export`, `/radio` and `/diff`, whose descriptions hold a word that starts with `to`. `/diff` is the last entry, after `/fast` and `/focus`, whose descriptions also start with `Toggle`; from no selection, the 27th Down selects it.
    - Static reading: the hint is the command's `argumentHint`, shown when the draft is a name found by the exact, case-sensitive lookup and one space. A command with argument completions lists them in place of the menu. The list is a Fuse search (threshold 0.3) over names (weight 3), display names, name parts and aliases (2) and display-name parts (1), plus commands whose description holds the query at a word start, sorted by: equal name; equal alias; shortest name with the query as prefix; shortest alias with it; Fuse score in tenths (description matches last); more description matches; a usage boost for prompt commands. Equal keys keep the matcher's input order (both sorts are stable); that order was not traced and is recorded as observed. The first entry is selected when the query, without `-`, `:` and `_`, starts its name, display name or an alias, or a part of one joined with the parts after it.
    - Negative path: no request, no proxy event, no history line; no file change apart from the timed session files and file-watch probe. Tab writes only the draft.
45. **Tab on aliases, names in other capitals, and notices wider than the screen.** [alias-tab-capitals-and-wide-notices-120x40](../../../fixtures/discovery/alias-tab-capitals-and-wide-notices-120x40.json) and [alias-tab-capitals-and-wide-notices-classic-120x40](../../../fixtures/discovery/alias-tab-capitals-and-wide-notices-classic-120x40.json), evidence `1ca81cb8-…` (`aclfs-1`, `aclfs-2`, `aclcl-1`, `aclcl-2`).
    - Mode: interactive at 120x40, the default (fullscreen) or the classic renderer, seeded onboarding, mock provider, no git.
    - Preconditions: the workspace of entry 36; no contributions.
    - Invocation, launch 2: the 19 aliases and 10 alias prefixes of entry 44, each with Tab. Launch 3: `/HE`; `/Hlep` and `/HLEP` with Enter; `/Clera` and `/HELP` with Esc, then Enter; `/EXIT` with Esc, cleared; `/Help` with Esc, then Enter. Launch 4: a 164-character `/nosuch …` with arguments, a 116-character name (`/x…x-tail`), a 143-character `/hlep …` with arguments and a 235-character name (`/y…y-end`), each submitted with Enter (Esc first for the two names); then `/` and Esc.
    - Observed, Tab: both renderers give the selections and drafts of entry 44 in all 87 readings of launch 2.
    - Observed, capitals: the menu filter ignores case (`/HE`, `/HELP`, `/Help` select `/help`; `/EXIT` `/exit`). A typed name is looked up in its own case: Enter gives `∷ Unknown command: /HELP` with no suggestion, `∷ Unknown command: /Help. Did you mean /help?`, `∷ Unknown command: /Hlep. Did you mean /help?`, `∷ Unknown command: /HLEP` and `∷ Unknown command: /Clera. Did you mean /clear?`. `/Hlep` and `/HLEP` draw the no-match row; `/Clera` lists `/clear` unselected.
    - Observed, wide rows: the composer wraps at cell 118 (at spaces, after a `-`, or else hard), continuation rows indented 2 cells, and grows to two or three rows. Notices wrap in a 110-cell text column (cells 2-111), arguments at spaces and a long name hard, continuation rows indented 2 cells, with a blank row after each notice. A name over 200 characters shows its first 200 and `…`. The no-match row wraps hard at cell 118 over two or three rows; Esc on it changes nothing. `history.jsonl` keeps each draft whole.
    - Observed, renderers: the same rows, wraps and notices in both. In the classic renderer the list and the no-match row sit below the composer's lower rule; when a three-row no-match row under a three-row composer reaches the screen's bottom, the screen scrolls and the header leaves it, and the next Enter draws the frame again from the top, header first. `/` lists 19 entries and `↓ 59 more`, cutting unselected descriptions to one row; Esc draws the frame again from the top.
    - Static reading: the menu filter lowercases the query; the lookup that runs a typed name is exact and case-sensitive; the suggestion compares case-sensitively within two edits; notice names are cut at 200 characters.
    - Negative path: no request and no proxy event. Launch 2 writes nothing; launches 3 and 4 write `history.jsonl` (`/Hlep`, `/HLEP`, `/Clera`, `/HELP`, `/Help`, then the four long drafts) and the session transcript.
46. **Argument rows after a completed name, and the hidden built-ins.** [argument-rows-and-hidden-commands-120x40](../../../fixtures/discovery/argument-rows-and-hidden-commands-120x40.json), evidence `1ca81cb8-…` (`ah-1`, `ah-2`).
    - Mode: interactive at 120x40, default (fullscreen) renderer, seeded onboarding, mock provider, no git.
    - Preconditions: the workspace of entry 36; no contributions.
    - Invocation, launch 2: `/tu`, `/mc`, `/plu`, `/conf`, `/fas`, `/col`, `/eff`, `/mod`, `/resu`, `/them`, `/outp` and `/perm`, each with Tab, Down, Down, Up and Tab, then cleared; `/tui c`; `/tui ` with Down and Tab; `/color ` then `p`. Launch 3: 25 names typed and cleared, among them `/agents`, `/AGENTS`, `/Agents`, `/agent`, `/heapdump`, `/HEAPDUMP`, `/pro-trial-expired`, `/workflow-launch-exec`, `/__remote-workflow`, `/sandbox`, `/SANDBOX`, `/vim`, `/version`, `/upgrade` and `/extra-usage`. Launches 4-8: one of `/agents`, `/pro-trial-expired`, `/workflow-launch-exec`, `/__remote-workflow` and `/sandbox` with Enter, read 4 s and 6 s later, then Esc.
    - Observed, argument rows: Tab completes the name with a space and lists its rows with nothing selected; Down selects the first row, Down the second, Up the first again, and Tab writes the selected value: `/tui classic`, `/mcp reconnect ` (then the row `all   Servers that failed or need sign-in`), `/plugins list` (from `/plu`, led by `/plugin (plugins)`), `/config autoCompact=` (then `autoCompact=true` and `autoCompact=false`), `/color red`, `/effort low`, `/model default`. Names without rows keep their draft on Down, Up and Tab. `/tui c` lists `classic` unselected, `/color p` lists `purple` and `pink`.
    - Observed, hidden rows: a hidden built-in is listed only for its exact name, in any case, first and selected: `/agents` shows `(removed) Ask {assistantName} to create/manage subagents, or edit .claude/agents/` before `/list-agents`, and `/agent` shows no `/agents`. `/heapdump`, `/pro-trial-expired`, `/workflow-launch-exec`, `/__remote-workflow` (two rows) and `/sandbox` (`◯ sandbox disabled (⏎ to configure)`) each show one entry. `/vim`, `/design-consent`, `/usage-credits`, `/voice`, `/remote`, `/install-slack-app`, `/rate-limit-options`, `/limit-reset`, `/extra-usage`, `/upgrade` and `/advisor` draw the no-match row; `/version`, `/session` and `/stub` list other commands unselected.
    - Observed, Enter: `/agents` prints `⎿  The /agents wizard has been removed.` and where to edit agents; `/pro-trial-expired` replaces the composer with a dialog (`Your {productName} trial has ended.`, `1. Upgrade to Max or Ultra` selected, `2. Add funds to continue with usage credits`), which Esc closes, leaving `❯ /pro-trial-expired` alone in the transcript; `/workflow-launch-exec` prints that no launch handoff is pending and nothing was executed; `/__remote-workflow` prints `error[not-remote-session]`; `/sandbox` prints `Sandboxing only works on macOS, Linux, and WSL2.`
    - Blocked: Enter on `/heapdump`. Its description names the Desktop as the dump's place, and its dump-folder search can reach folders outside the profile and the probe root on this machine, so it was not run.
    - Static reading: argument completions replace the menu while the draft is the name and arguments, and Tab writes the selected one. Hidden commands are left out of the fuzzy index; one is added as the first entry only when the lowercased query equals its name or display name and no listed command has that name.
    - Negative path: no request and no proxy event. Launches 2 and 3 write nothing; each of launches 4-8 writes its command to `history.jsonl` and a session transcript.
47. **The classic renderer's list on small screens, and its padding.** [classic-list-size-70x24](../../../fixtures/discovery/classic-list-size-70x24.json), [-60x20](../../../fixtures/discovery/classic-list-size-60x20.json) and [-40x20](../../../fixtures/discovery/classic-list-size-40x20.json); [classic-list-padding-70x24](../../../fixtures/discovery/classic-list-padding-70x24.json), [-60x20](../../../fixtures/discovery/classic-list-padding-60x20.json) and [-40x20](../../../fixtures/discovery/classic-list-padding-40x20.json). Evidence `a0920dbf-…` (`cls70-1` to `cls40-2`, `clsb70-1` to `clsb40-2`, two runs per size).
    - Mode: interactive, classic renderer (`settings.json` `tui` `"default"`), seeded onboarding, mock provider, no git; each size from launch 1 on.
    - Preconditions: the workspace of entry 36; no contributions.
    - Invocation, size case: `/`, then Up, Down, Down ×79 and Esc; `/he`, then Down ×10 and Esc; `/zzq` and Esc; `@`, then Down ×12 and Esc.
    - Invocation, padding case: `/nosuch1` to `/nosuch8`, each submitted with Enter; then `/`, `/hel`, `/he`, `/zzq` and `@`, each opened, closed with Esc and cleared.
    - Observed, size: the list takes half the screen's rows, at least 6 and at most 3 fewer than the screen: 12 rows at 70x24 and 10 at 60x20 and 40x20. A longer list draws one entry row fewer and an indicator row (`↓ b more`, `↑ a more`, or both two spaces apart): 11 entries at 70x24 and 9 at the other sizes. The menu lists the 78 classic entries, and the 79th Down returns to the first. The window keeps up to half its entry rows above the selection (5 or 4). Other descriptions are cut with `…`, and the selected one wraps onto a second row when the list is longer than its size or shorter than it. `/he`'s ten matches fill the 20-row sizes' list exactly, without an indicator, and there the selected entry is cut too; at 70x24 they fit with the selection wrapped. When every entry fits whole, all descriptions wrap (`/hel` at 70x24 in the padding case). The fixtures' `windowModel` matched every position of the menu and `/he` walks in all six runs. The bare `@` list's 11 rows fit at 70x24; at 20 rows it shows 9 and `↓ 2 more`.
    - Observed, labels at 40 columns: names are cut from the start to 14 cells (`…low-authoring`), as in the fullscreen menu of entry 39. The header shows the product, model and billing on separate rows and the launch folder cut with `…`.
    - Observed, padding: the no-match row and a list shorter than the list's size are followed by blank rows up to that size, and the row after the frame stays blank. Where the frame meets the screen's bottom, opening even the one-row no-match row scrolls the screen: the composer moves up to row 9 at 70x24 (24 − 3 − 12) and row 7 at the 20-row sizes, and never sits lower while a list is open (`listViews`). Esc closes the list; the composer does not move down, and the rows the list held stay blank.
    - Observed, after an Enter: while the header, the transcript and the frame fit on the screen, the screen shows them again from its top row; once they do not fit, the new notice and frame follow the earlier ones. Each unknown command adds `∷ Unknown command: /nosuchN` and a blank row.
    - Static reading: a non-overlay list's size is max(1, min(max(6, floor(rows / 2)), rows − 3)); a longer list shows an indicator row in its last row; the empty-list message is followed by size − 1 blank rows.
    - Negative path: no request and no proxy event. The size case changes no file apart from the timed effects; the padding case writes `history.jsonl` (the eight unknown commands, in order) and its session transcript.
48. **The open @ list's word rule.** [mention-word-rule-120x40](../../../fixtures/discovery/mention-word-rule-120x40.json) and [mention-word-rule-git-120x40](../../../fixtures/discovery/mention-word-rule-git-120x40.json), evidence `ac096a73-6694-4201-9f0d-61322a767875` (`word-1`, `word-2`, `wordg-1`, `wordg-2`; [probe conditions](#probe-conditions-for-entries-48-54)).
    - Mode: interactive at 120x40, default (fullscreen) renderer, seeded onboarding, mock provider. `word` runs outside git; `wordg` runs with git on `PATH` in a repository with two commits.
    - Preconditions: the files of mention-submit-120x40 (README.md, notes.txt, the ignored secret.log, src/lib.rs, src/app/main.rs, src/app/util.rs and docs/guide.md); no contributions.
    - Invocation, launch 2: the list is opened for `@src\app\`, `@src` or `look at @src`. Then a second part is typed in one write: `@READ`, a lone `@`, ` READ`, a lone space, `,READ`, `;READ`, `!READ`, `=READ`, `+READ`, `、READ`, `(READ`, `,@READ` or a lone `,`. Each is read, and Tab follows `@READ`, ` READ`, `,READ` after `@src` and `,@READ`. Also typed: `@./`, then ` READ`; `hello`, then ` READ`; and, in one write into an empty draft, `@src\app\@READ`, `x@src`, `@src READ` and `@src,READ`. `wordg` runs this launch with `/` paths.
    - Invocation, launch 3: the same second parts pasted. Also pasted into an empty draft: `@src`, `@src\app\@READ`, `@src READ` and `x@src`.
    - Invocation, launch 4: ` READ` and `@READ` sent as two writes, 0, 20, 100 or 400 ms apart. ` READ`, `,READ` and `@READ` sent one write per character, 30 ms apart.
    - Observed, after a path: the list keeps searching for the word after an `@` that follows a path. `@READ` lists README.md after `@src\app\` and after `@src`. Tab then gives `@src\app\@README.md` or `@src@README.md`, with no space, and the README.md row stays. A lone `@` closes the list. Typed into an empty draft, `@src\app\@` opens nothing, and `READ` after it lists nothing.
    - Observed, bare words: with the list open, ` READ` lists README.md after `@src\app\`, `@src` and `look at @src`. Tab writes `README.md` in place of `READ`, with no `@` and no space. A lone space closes the list.
    - Observed, punctuation: a word after `,`, `;`, `!`, `=`, `+` or `、` also lists README.md, and `,@READ` gives `@src,@README.md`. `(READ` closes the list, because `(` is a path character and the token becomes `@src(READ`. A lone `,` closes the list. With no list open (`hello`, then ` READ`), nothing is listed.
    - Observed, folder listing: `@./` lists the workspace's own entries with `docs/` selected; folders end in `/`. ` READ` typed after it closes the listing.
    - Observed, empty draft: `@src\app\@READ`, `x@src`, `@src READ` and `@src,READ` typed in one write into an empty draft list nothing.
    - Observed, pasted: the pasted second parts give the same rows, drafts and drawn cursors as the typed ones. Pasted into an empty draft, `@src` opens the list, and the other three texts list nothing.
    - Observed, split writes: as two writes 0-400 ms apart, the second part lists nothing after its second write, since the first write alone (` ` or `@`) closes the list. One write per character lists nothing either. Even two writes 0 ms apart were handled as two changes in both runs.
    - Observed, git: the same results with `/` separators: `@src/app/@READ` gives `@src/app/@README.md`, and the punctuation and bare-word cases list README.md.
    - Static reading: in chunk-7efwbsvy.js, the composer's suggestion effect runs once for each change of the draft.
      - With no list open, a file search starts only when the text before the cursor ends in an `@`, at its start or after whitespace (`RTo`), followed by path characters or a quoted path.
      - While a file list is open, the token at the cursor goes on as the query (`bM`, then `kTo`: the last `@` and the path characters after it, or a bare run of path characters). With no token, the search is cancelled and the list closes.
      - Path characters are letters, digits, marks, `_`, `-`, `.`, `/`, `\`, `(`, `)`, `[`, `]`, `~` and `:`.
    - Negative path: no request, no proxy event, no history line, and no file change apart from the timed session files and file-watch probe.
    - Not controlled: the console's read boundaries. A write that the console delivers in more than one read is stood in for by separate writes.
49. **The Args row under refusals.** [slash-args-row-120x40](../../../fixtures/discovery/slash-args-row-120x40.json), evidence `21896b3a-2dcf-431a-bb65-71238cf83f11` (`args-1`, `args-2`).
    - Mode: interactive at 120x40, default (fullscreen) renderer, seeded onboarding, mock provider, no git. The profile is an API key profile, with `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` and `ANTHROPIC_BASE_URL` set.
    - Preconditions: the workspace of entry 36; no contributions. The secret-like arguments were invented for the probe.
    - Invocation, launches 2-5: each name in the comparator's off-for-setup table, typed with the argument `x`, then Enter and Esc. That is 27 names, from `/advisor` to `/web-setup`; `/logout` is left out because it runs.
    - Invocation, launch 6: `/upgrade` with an Anthropic key, `Bearer` and a value, a GitHub token, an AWS key id, `key=<key> rest`, and `sk-short`.
    - Invocation, launch 7: `/design <key>`, `/nosuch <key>`, `/Upgrade x`, `/upgrade   a  b  `, and `/upgrade` with thirty words.
    - Invocation, launch 8: `/agents now`, `/workflow-launch-exec now`, `/__remote-workflow now`, `/sandbox now` and `/pro-trial-expired now`.
    - Observed, refusals: two notices, each followed by a blank row: the reason, then `∷ Args from /<name>: x`.
      - 19 names give `∷ /<name> needs a {assistantName} subscription. This session uses ANTHROPIC_API_KEY instead.`
      - `/advisor`, `/artifact-diagramming`, `/design`, `/design-login`, `/design-sync`, `/import` and `/skill-doctor` give `∷ /<name> isn't available while CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC is set.`
      - `/install-github-app` gives `∷ /install-github-app isn't available while ANTHROPIC_BASE_URL is set.`
      - Esc after the notices changes nothing.
    - Observed, secret-like arguments: the Args row masks them.
      - An Anthropic key, a GitHub token and an AWS key id each become `<token>`.
      - `Bearer <value>` becomes `Bearer <token>`, and `key=<key> rest` becomes `key=<token> rest`.
      - `sk-short` is shown as typed.
      - `/design <key>` gives the nonessential-traffic reason and `Args from /design: <token>`.
    - Observed, unknown names: `/nosuch <key>` gives `∷ Unknown command: /nosuch` and `∷ Args from unknown skill: <token>`. `/Upgrade x` gives `∷ Unknown command: /Upgrade` with no suggestion, then `∷ Args from unknown skill: x`.
    - Observed, spaces: `/upgrade   a  b  ` gives `Args from /upgrade: a  b`, with the ends trimmed and the inner double space kept. Thirty words wrap in the notice column at spaces, with continuation rows indented two cells.
    - Observed, hidden commands: a hidden built-in typed with an argument runs, and no Args row is drawn.
      - `/agents now` prints that its wizard was removed.
      - `/workflow-launch-exec now` prints that no launch handoff is pending.
      - `/__remote-workflow now` prints `error[not-remote-session]`.
      - `/sandbox now` prints that sandboxing only works on macOS, Linux and WSL2.
      - `/pro-trial-expired now` opens its dialog, and Esc leaves `❯ /pro-trial-expired now` in the transcript.
    - Observed, history: every submitted line is written without its trailing spaces (entry 50). The seven lines holding a secret-like argument are left out: five in launch 6 and `/design <key>` and `/nosuch <key>` in launch 7. `/upgrade sk-short` is written.
    - Blocked: a command marked sensitive. No command of 2.1.337 sets `isSensitive`; `iAe`, `vln` and the local-command record only read the property, so no case can mark one. Static reading only: such a command's arguments become `***`, and the interactive path leaves out the Args row.
    - Static reading: slash dispatch is in chunk-7ret7g8y.js.
      - A name that resolves to no command is checked, in order, for a policy refusal, a plugin that is off, and a command that is off for this setup (`z6l` and its table in chunk-4fq0bqww.js).
      - With a refusal and non-empty arguments, a second warning `Args from /<typed>: <args>` is added. `<args>` is `afe(args)` (chunk-sgwgm3b0.js), which replaces secret-like text (`sk-` keys, Bearer and Basic values, AWS key ids, GitHub, GitLab and Slack tokens, JWTs, Google keys) with `<token>`, `Bearer <token>` or `<jwt>`.
      - A name that resolves to a command, hidden or not, runs it.
    - Negative path: no request and no proxy event. Each launch writes `history.jsonl` and a session transcript.
50. **The history line as typed.** [history-line-as-typed-120x40](../../../fixtures/discovery/history-line-as-typed-120x40.json), evidence `21896b3a-…` (`hist-1`, `hist-2`).
    - Mode: interactive at 120x40, default (fullscreen) renderer, seeded onboarding, mock provider, no git.
    - Preconditions: the workspace of entry 36; no contributions. Around each `/logout` launch (5-8), the probe copied `.claude.json` and `settings.json` before it and wrote them back after it. `history.jsonl` grows across launches.
    - Invocation, launch 2: `/tui  fullscreen`, `/tui fullscreen  `, `  /tui fullscreen`, `/tu` then Tab, and `/tui f` then Tab, each followed by Enter and Esc.
    - Invocation, launch 3: `/model  default`, `/model default  `, `/model  `, `/mod` then Tab, and `/model d` then Tab, the same way.
    - Invocation, launch 4: `/login  `, `/login  now  `, and `/logi` then Tab.
    - Invocation, launches 5-8: one each of `/logout`, `/logout  `, `/logout  now  `, and `/logo` then Tab, with Enter.
    - `history.jsonl` was read after each launch.
    - Observed, history: a line is written as typed, minus its trailing spaces; leading and inner spaces are kept. `/tui  fullscreen` stays `/tui  fullscreen`, `/tui fullscreen  ` becomes `/tui fullscreen`, and `  /tui fullscreen` stays as it is. `/model  ` becomes `/model`, and `/login  now  ` becomes `/login  now`.
    - Observed, after Tab: the space Tab added is not written. `/tu` Tab gives `/tui`, `/tui f` Tab gives `/tui fullscreen`, `/model d` Tab gives `/model default`, `/logi` Tab gives `/login`, and `/logo` Tab gives `/logout`. `/mod` Tab gives `/model`, the same as the session's previous line, so nothing is written (entry 42).
    - Observed, transcript: the command is drawn with single spaces and no leading ones (`❯ /tui fullscreen`, `❯ /login now`), and it runs as usual.
      - `/tui ` prints its usage line.
      - `/model  ` and `/mod` Tab open the model picker, and `/model  default` sets the model.
      - Each `/login` opens the login menu, and Esc prints `⎿  Login interrupted`.
    - Observed, `/logout`: every form runs. The main screen shows `Successfully logged out from your Anthropic account.` and the process exits with status 0. It removes `customApiKeyResponses` from `.claude.json` and sets `hasCompletedOnboarding` to false (`logoutStateChanges`). `settings.json` is unchanged.
    - Static reading: in chunk-z9jryxrj.js, `vln` keeps a submitted line out of history in three cases: pasted text in it holds secret-like text; the trimmed line starts with `!` and the rest holds such text; or it starts with `/` and the text after the `/` holds such text. For a command marked sensitive, the test is whether `iAe` finds its arguments sensitive. `/logout` (chunk-7v9jayet.js) clears the stored login and onboarding and exits 200 ms later.
    - Negative path: no request and no proxy event. Launches 2 and 3 also modify `settings.json`. Launches 2-4 write a session transcript; launches 5-8 change only `history.jsonl` and `.claude.json`.
51. **Nested and indented front-matter keys.** [front-matter-nesting-120x40](../../../fixtures/discovery/front-matter-nesting-120x40.json), evidence `b185daf8-22d1-4e10-8edc-468b3fb983dd` (`fm-1`, `fm-2`).
    - Mode: interactive at 120x40, default (fullscreen) renderer, seeded onboarding, mock provider, no git.
    - Preconditions: the workspace of entry 36. The profile's `commands/` holds seven commands and its `agents/` six agents, listed in `contributions`:
      - `fm-nested` and `fma-nested`: `description` nested under `metadata:`.
      - `fm-indented`: its only key indented two spaces. `fma-indented`: a top-level `name`, with `description` indented two spaces. `fma-allindented`: both keys indented two spaces.
      - `fm-mixed`: a top-level `argument-hint`, then an indented `description`. `fm-after`: a top-level `description`, then an indented `argument-hint`.
      - `fm-both` and `fma-both`: a top-level `description` and a nested one.
      - `fm-tab`: its only key after a tab. `fma-tab`: a top-level `name`, with `description` after a tab.
      - `fm-top` and `fma-top`: plain front matter.
    - Invocation: each `/fm-…` and each `@fma-…`, typed, read and cleared; then `/fm-` and `@fma`.
    - Observed, commands:
      - `/fm-nested` shows the body's first line (`Body first line nested.`), since a nested `description` is not read.
      - `/fm-indented` shows its description: front matter whose keys are all indented the same is read.
      - `/fm-mixed` and `/fm-after` show the body's first line. A key indented under a top-level key with a plain value breaks the parse, and every key is lost, a top-level `description` included.
      - `/fm-both` shows the top-level description.
      - `/fm-tab` shows its description, since the retry turns the tab into spaces.
      - Each description is followed by ` (user)`.
    - Observed, agents:
      - `@fma-nested`, `@fma-indented` and `@fma-tab` list no agent row, only file paths. Their front matter has no top-level `description` after the parse; for the last two, the parse fails even after the retry.
      - `@fma-allindented` lists `* fma-allindented (agent)   All-indented agent description`, and `@fma-both` lists the top-level description.
      - `@fma` lists the three agents `fma-allindented`, `fma-both` and `fma-top`, with their descriptions in one column.
    - Static reading: chunk-vat4xdyc.js reads the block between the `---` lines as YAML. If that fails, it parses the block again with values quoted, leading tabs replaced by two spaces and CRLF line ends made LF. If that also fails, the front matter is empty. A command's description is the top-level `description`, else the body's first line. An agent needs a top-level `name` and `description`.
    - Negative path: no request, no proxy event, no history line, and no file change apart from the timed effects. The rows with absolute paths (`{runDir}`) hold for this evidence's run directories only (entry 33).
52. **The scrolled transcript's top row.** [scrolled-transcript-top-row-120x40](../../../fixtures/discovery/scrolled-transcript-top-row-120x40.json) and [-80x24](../../../fixtures/discovery/scrolled-transcript-top-row-80x24.json), evidence `d2d39ff4-65c4-42a2-877a-6f87ef33b91a` (`scroll120-1`, `scroll120-2`, `scroll80-1`, `scroll80-2`).
    - Mode: interactive, default (fullscreen) renderer, seeded onboarding, mock provider, no git; 120x40 or 80x24 from launch 1 on.
    - Preconditions: the workspace of entry 36; no contributions.
    - Invocation, launch 2: `/nosuchthing1` to `/nosuchthing22` (14 at 80x24), each submitted with Enter.
    - Invocation, launch 3: `/zz01` to `/zz16` (12 at 80x24), each with arguments of 380, 260, 150 and 40 characters in turn and submitted with Enter; then PageUp three times and PageDown three times.
    - Observed, layout: the transcript uses rows 0-34 at 120x40 and rows 0-18 at 80x24. Its newest row stays on the last of these rows once it scrolls. Each notice is followed by a blank row. An unknown command with arguments adds `∷ Args from unknown skill: …`, wrapped at spaces, which takes 1-4 rows at 120x40 and 1-7 at 80x24.
    - Observed, row 0: when the offset leaves only the last row of an entry on row 0, row 0 stays blank and that entry is not drawn. The rule held for two kinds of entry:
      - a one-row notice whose blank row above it is off the screen: at 120x40 in `u18s`-`u22s`, `p1`, `p2`, `p4` and `p5`; at 80x24 in `u10s`-`u14s`, `v05s`, `v06s`, `v09s`, `v10s`, `p2` and `p4`;
      - the last row of a 7-row Args notice at 80x24, in `v04s`, `v08s`, `v12s` and `p6`.
    - Observed, entries with two or more rows on the screen: each is drawn from its first visible row: the header's last two rows, rows 3-4 of a 4-row notice, both rows of a 2-row one, and rows 3-7 of a 7-row one. Every other row equals the whole transcript (`topRow`).
    - So the comparator leaves out any entry whose only row on the screen is its last, not only one-row notices. That answers the question ticket 19 queued.
    - Observed, paging: PageUp and PageDown move the transcript by half its height, rounded down: 17 rows at 120x40 and 9 at 80x24. The same rule holds at each offset. While the transcript is not at its bottom, `Jump to bottom (ctrl+End) ↓` is drawn over its last row, from column 47 at 120x40 and 27 at 80x24, and the rest of that row keeps its text. The third PageDown returns to the bottom and removes the hint.
    - Static reading: chunk-jejvrp4j.js holds the scroll box, which keeps the transcript at its bottom while it is sticky. chunk-95501bc6.js draws the jump hint. Which rows are drawn when an entry is cut at the top was not traced, so the rule is observed only.
    - Negative path: no request and no proxy event. `history.jsonl` holds every submitted line in order, and the session transcript is written.
53. **Wide and emoji descriptions in the menu.** [menu-wide-descriptions-120x40](../../../fixtures/discovery/menu-wide-descriptions-120x40.json) and [-80x24](../../../fixtures/discovery/menu-wide-descriptions-80x24.json), evidence `b185daf8-…` (`wide120-1`, `wide120-2`, `wide80-1`, `wide80-2`).
    - Mode: interactive, default (fullscreen) renderer, seeded onboarding, mock provider, no git; 120x40 or 80x24 from launch 1 on.
    - Preconditions: the workspace of entry 36. The profile's `commands/` holds five commands, listed in `contributions`:
      - `/wide-cjk`: `漢字かなカナ` 17 times;
      - `/wide-odd`: `x`, then 100 `漢`;
      - `/wide-emoji`: `Emoji 👍 row ✨ ` 14 times;
      - `/wide-zwj`: a family ZWJ sequence, a flag and a thumbs-up with a skin tone, with words between them, 8 times;
      - `/wide-short`: `短い説明 👍`.
    - Invocation: each `/wide-…`, typed, read and cleared; then `/wide-` and Down five times.
    - Observed, cut: the menu cuts descriptions by terminal cells, not by characters. A description row starts at column 32 and holds at most 86 cells at 120x40 (cells 32-117) or 46 at 80x24 (cells 32-77). A CJK character, `👍` or `✨` takes two cells and is never split.
      - `/wide-cjk`: the first row holds 43 characters (86 cells), or 23 at 80x24. The second row holds 42 (22) and `…`, because one more character and `…` would not fit.
      - `/wide-odd`: the first row holds `x` and 42 `漢` (22 at 80x24); the next `漢` would end past the last cell. The second row holds 42 (22) `漢` and `…`.
      - `/wide-emoji`: the first row breaks at the last space that fits, and the second ends with `…` on cell 117 or 77.
      - `/wide-short` fits on one row, followed by ` (user)`.
    - Observed, list: `/wide-` lists the five commands, each long one on two rows. Down moves through them as through other two-row entries, and the fifth Down returns to `/wide-cjk`.
    - Not measured: `/wide-zwj`. The inbox console host keeps only the first code point of a ZWJ sequence, a flag or a skin-tone pair, both in its screen and in the raw output it sends. So its rows show `👨`, `🇯` and `👍`, not what the comparator wrote or how it measured those sequences.
    - Static reading: in chunk-1tzdr64q.js, an entry takes two rows when its description, measured in cells, is wider than the space after the name column. The first row is cut at that many cells, then back to its last space if the cut falls inside a word. The rest is cut to the same width with `…`.
    - For the queue item: the comparator cuts by cells, as P03's `wrap::words` wraps; a cut by characters, as in `menu.rs`, gives different rows for these descriptions.
    - Negative path: no request, no proxy event, no history line, and no file change apart from the timed effects.
54. **Folder suggestions inserted from the @ list.** [mention-folder-insert-120x40](../../../fixtures/discovery/mention-folder-insert-120x40.json), [-80x24](../../../fixtures/discovery/mention-folder-insert-80x24.json), [mention-folder-insert-git-120x40](../../../fixtures/discovery/mention-folder-insert-git-120x40.json) and [-git-80x24](../../../fixtures/discovery/mention-folder-insert-git-80x24.json), evidence `9aed815f-5ed5-434b-a323-8bcdd12e8ad0` (`fold120-1` to `fold80-2`, `foldg120-1` to `foldg80-2`, two runs per case).
    - Mode: interactive, default (fullscreen) renderer, seeded onboarding, mock provider; 120x40 or 80x24. `fold` runs outside git; `foldg` runs with git on `PATH` in a repository with two commits.
    - Preconditions: `fold` launch 2 uses the workspace of entry 36 (alpha.txt, alpine/one.txt, …). `fold` launch 3 and `foldg` use the files of mention-submit-120x40 (src/lib.rs, src/app/main.rs, …). No contributions.
    - Invocation: `@alp` with Down Tab, Down Enter, Tab, Down Down Tab and Down Down Down Tab; `@alpine` with Tab; `look at @alp` with Down Tab; `@src` with Down Tab, Down Enter, Tab and Down Down Tab. A `Z` was typed after each.
    - Observed, a whole suggestion: Tab or Enter writes the folder `alpine\` as `@alpine\` followed by one space, and closes the list. The drawn cursor is on the cell after the space (column 11), and the `Z` lands after the space. Files (`alpha.txt`, `alpine\one.txt`) also get one space, after `look at ` too. In git, the suggestions under `@src` share only `src`, no longer than the query, so Down Tab, Tab and Down Enter give `@src\ ` (column 8). Down Down Tab gives `@src/app\ ` (column 13).
    - Observed, a common prefix: when the suggestions share a prefix longer than the query, Tab writes only that prefix, with no space, and keeps the list open with the same selection. `@alpine` Tab gives `@alpine\`, and the `Z` lands right after the `\`. Outside git, `@src` with Tab, Down Tab or Down Down Tab gives `@src\` (column 7). Enter still writes the selected entry whole with a space: Down Enter on `@src` gives `@src\ ` (column 8).
    - Correction: the notes of mention-keys-120x40 and -80x24 ("with no space after it") and of mention-list-git-commits-120x40 and -80x24 ("with no space") were wrong, and their own drawn cursors show the space. Branch commit `7a28825` corrected the four notes and changed nothing else in them.
    - Static reading: in chunk-7efwbsvy.js, Tab on an open file list takes the common prefix of all the listed suggestions (`tda`). When that prefix is longer than the token after `@`, Tab writes the prefix with no space and searches again. Otherwise Tab writes the selected suggestion, or the first one, through `oTe` as complete, which adds one space after a file or a folder and closes the list. Enter on a selected suggestion writes it the same way.
    - Negative path: no request, no proxy event, no history line, and no file change apart from the timed effects.

Unverified:

- colors;
- Windows Terminal itself; sizes other than 120x40, 80x24, 70x24, 60x20 and 40x20; contributed commands below 80 columns; and the header at 40 columns;
- at 80x24: a submitted mention in a git repository;
- in the menu and the @ list: Home, End, Ctrl+P, Ctrl+N and Shift+Tab, and quoted paths with spaces (Tab when the suggestions share a prefix longer than the query outside git is in entry 54);
- in the classic renderer: panels other than `/help` and `/model`, `/tui fullscreen`, scrollback after many turns, and a git workspace;
- launch 1's marketplace record under load in a workspace without git, and whether git's own ssh connected in the git runs before entry 34;
- profiles signed in to an account;
- clashes of a project command with a built-in command, of a plugin command with a user command, and of an agent with a built-in agent;
- YAML errors other than an unclosed `[`, an unterminated `"` and the indentation of entry 51;
- running a skill, a plugin command or an MCP prompt (`prompts/get`), and what is sent for them;
- plugin hooks and MCP servers, remote marketplaces, other install scopes, and disabling or uninstalling a plugin;
- MCP tools, "Use this and all future MCP servers", user-scope and remote servers, a server that fails to start, and list-changed notifications;
- what is sent for a file between Read's token and byte limits, an image or PDF, a binary file with a text extension, a directory with many entries, a range past the end of a file, the `#L5` form, a path that permissions deny, a user-scope, plugin or built-in agent, a binary resource, a resource template, a failing `resources/read`, and two resource mentions in one prompt;
- what the model does with an attachment, an agent mention or a resource, since the mock replies `ok`;
- when the effort notice, the footer suffix and the boot write start, to better than 0.2 s, and whether they count from the first frame or from an earlier point (the session files were timed to the millisecond in entries 17 and 25);
- how often each order of tied @ matches occurs on other machines, file systems or workspace sizes, beyond the counts in entry 24;
- what creates the temporary directory's `claude/` folder, and the file-watch probe in a process that exits before it settles;
- what delays `busy` after a plain prompt, a project command or an agent mention, compared with a file-mention prompt (entry 31); the session-file timing of longer, streaming or interrupted turns, of `/clear` while a turn runs, and of panels other than `/help` and `/model`;
- which `.claude.json` key the trust check reads for a linked worktree (entry 27 seeded both keys), a subfolder of a worktree, nested repositories and submodules;
- a submitted mention from a repository subfolder or a worktree, and in the git status reminder: more than five commits, a status over 2000 characters, staged changes, a detached HEAD and a repository with a remote;
- how far the session-file and probe times spread: `sessionFiles` gives the ranges of `5efc55bc-…`, and the verification of `54a402e` saw values up to about 40 ms outside them, with the same order;
- whether panels and dialogs other than `/help` and `/usage` also end the effort notice early, and why a panel ends it;
- Enter on `/heapdump` (blocked: its dump-folder search can reach folders outside the profile and the probe root), and the other options of the `/pro-trial-expired` dialog;
- the input order the command matcher keeps for equal keys, which entry 44 records as observed but did not trace, and the tie order with contributed commands;
- argument rows beyond the first five of a list, and running a value written by Tab from them;
- the Args row and the history line for a command marked sensitive (blocked: no command of the pinned build sets `isSensitive`, entry 49), and history lines with pasted content or a `!` line, which entry 50 gives only as a static reading;
- a write that the console delivers in more than one read; entry 48 stands it in with separate writes;
- `/login` carried through, and `/logout` from a profile signed in to an account (entry 50 opens and interrupts the login menu only);
- ZWJ sequences, flags and skin-tone modifiers in a description, which the inbox console host reduces to their first code point (entry 53), and wide text in the @ list, in the classic renderer and in other rows;
- the top-row rule of entry 52 in the classic renderer, under an open list, and for entries other than notices (prompts, replies and tool rows); also which renderer code leaves the entry out;
- entry 51's file rows in other run-directory forms.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-06, integration under owner delegation: `w2/tip` (`1a6c29d`) was merged into `main` with `--no-ff` as `284630449fd9c4086bc951845389045381d7f1d5`, without conflict. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests.
  - Integrated: the entries above, with their 8 fixtures under `fixtures/discovery/` and the timed effects `09b62de4-…`.
  - These record the comparator's behavior; they are not a Ryuzi delivery. The final verifier re-measured only the slash menu (`5ae624ba-…`); the other seven fixtures rest on the round-2 check at `e9fdd98`, whose files are identical (wave 2 report, finding 5).
  - Still open: the unchecked Measurement item above.
- 2026-12-07, integration under owner delegation: `c03/w3-c03-contributed-commands-and-mentions` (`3f3b98b`) was merged into `main` with `--no-ff` as `b25784c69e886e37d4a3b49ce76369fe17f9032c`, without conflict. The merge kept `main`'s copies of `fixtures/terminal/composer-editing-120x40.json` and ticket 02, so no merged file cites the deleted `789703f0-…` capture. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests, and every fixture parses.
  - Integrated: entries 9–16, with their 8 fixtures under `fixtures/discovery/`. The [register](../../../plans/compatibility-register.md) and the M0 exit cell of the [delivery map](../../../plans/README.md) list them. Their D2 and D3 references now cite [ADR 0004](../../../docs/adr/0004-own-profile-and-environment-namespace.md) and [ADR 0005](../../../docs/adr/0005-project-settings-under-ryuzi-directory.md).
  - These record the comparator's behavior; they are not a Ryuzi delivery. The final verifier reproduced all 8 at `3f3b98b` (`fd6cff27-…`) and rejected none (wave 3 report, outcome table).
  - Accepted with the integration and left for wave 4 (wave 3 report, finding 7): every launch's file list shows `modified sessions/{pid}.json` as a fixed change, although whether it is seen depends on when the observer looks; `slash-menu-120x40.json` uses `{pid}`, `{hash}` and `{timestamp}` without defining them; `user-commands-120x40.json` says `proxyConnections` where the others say `proxyEvents`; and the generators kept in the evidence `driver/` folders would undo two rounds of corrections if rerun.
  - Still open: the unchecked Measurement item above (signed-in mode, Windows Terminal).
- 2026-12-07, wave 4 (`c03/w4-session-timing-and-key-form`, from `main` at `03a8f84`): entries 17-23, with four new fixtures under `fixtures/discovery/` and edits to the sixteen existing ones. Not yet integrated.
  - Finding 7 of the wave 3 report is addressed:
    - Session files are now `timedFiles` in every fixture that lists a change to them, with their timeline in `sessionFiles`.
    - `{pid}`, `{hash}` and `{timestamp}` are defined.
    - `user-commands-120x40.json` says `proxyEvents`.
    - Every new evidence `driver/` folder has a README that says not to rerun its scripts. The earlier `driver/` folders are left as they were.
  - ADR 0015's "rewritten twice in its first second" does not match entry 17. The ADR is left for the owner to restate.
  - The comparator's hash matched before the first probe and after the last.
  - The probe root lay outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` between it and the drive root.
  - The captures were scanned for the account name, the host name and real-profile markers, and only the host name occurred (in `pidDomain`). It was redacted, and each evidence `REDACTIONS.md` lists the files.
  - Credential Manager held 41 target names before and after the runs. The list of names taken before the runs was lost from the shared scratchpad, so the check after them compared the count and looked for the comparator's names. None of the names was the comparator's, and nothing was deleted.
- 2026-12-07, wave 4 correction round (on `c03/w4-session-timing-and-key-form`, after `1fd3894`). The independent verifier rejected mention-list-80x24, mention-breadth-120x40 and mention-submit-120x40. It saw `src\app\main.rs` drawn before `src\app\util.rs`, outside git, in 1 of 6 relaunches.
  - Re-measured in `5efc55bc-…`. The new runs agreed with each other and with the verifier: the order of the two tied files varies between processes (entry 24). The three fixtures now use `{tiedFile 1}` and `{tiedFile 2}`, and the eight full runs agreed with them.
  - Hygiene, all from the same evidence:
    - The first-launch and classic readings in `sessionFiles` and entry 17 are replaced by watcher timings.
    - `sessions/{pid}.json`'s `busy` status is recorded.
    - The file-watch probe is listed as `timedTemp` (entry 25).
    - The 80x24 exit write is in the launch-level lists.
    - Three onboarding or classic launch lists gain `modified sessions/{pid}.json`.
    - esc-in-filtered-menu.json has no session-file lists and is unchanged.
  - ADR 0015 still differs from the measurements on `sessions/{pid}.json` and on the probe's times (entry 17's finding). The ADR is left for the owner to restate.
  - The comparator's hash matched before the first probe and after the last.
  - The probe root lay outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` between it and the drive root. It was removed after staging.
  - The captures were scanned for the account name, the host name, the home path and real-profile markers. Only the host name occurred, in 356 files. It was redacted, and the evidence `REDACTIONS.md` lists the files.
  - Credential Manager held the same 41 target names before and after the runs. The names were compared, and nothing was added or deleted.
- 2026-12-07, wave 4 second correction round (on `c03/w4-session-timing-and-key-form`, after `54a402e`). The independent verifier rejected no fixture and raised three wording points. All three are fixed by rewording; no comparator run was needed, and no comparison changes.
  - Entry 25 now counts 23 launch-level `timedTemp` lists in 12 fixtures, not 24.
  - esc-in-filtered-menu.json gains the session-file and probe normalization of the other fixtures with step lists only. None of its listed steps changed a session file in either run of `a8461d81-…` (read again, not re-measured), so it still has no `timedFiles`. The Timed effects section, entry 17 and entry 25 now say so.
  - The millisecond ranges in `sessionFiles`, the Timed effects section and entries 17 and 25 are now the smallest and largest values of `5efc55bc-…`, not bounds. The verifier's 50 processes fell outside several of them, by up to about 40 ms, and every order held. The normalizations of all 20 fixtures now describe the order and leave the times to `sessionFiles`.
  - The comparator's hash still matched the pinned value. No probe directory, process or Credential Manager entry was created in this round.
- 2026-12-07, integration under owner delegation: `w4/tip` (`033ad69`), which carries `c03/w4-session-timing-and-key-form` (`d8d1400`) and the [wave 4 report](../waves/w4.md), was merged into `main` with `--no-ff` as `3dbc9eaa57ea36e1749c273746d1bb39b54a0ba9`, without conflict. On that commit the root crate passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, with the ignored pseudo-console and live print lanes; both tools pass fmt, Clippy with `-D warnings` and their tests; and every fixture and clearance parses.
  - Integrated: entries 17–25, with the four new fixtures under `fixtures/discovery/` (`slash-menu-80x24`, `mention-list-80x24`, `mention-breadth-120x40` and `agent-and-resource-mentions-120x40`) and the edits to the sixteen earlier ones. This settles the wave 3 report's finding 7, which the previous integration left for wave 4. The [register](../../../plans/compatibility-register.md) and the M0 exit cell of the [delivery map](../../../plans/README.md) list them.
  - These record the comparator's behavior; they are not a Ryuzi delivery. Round 3 (`e9feb437-…`) confirmed all 20 fixtures at `d8d1400` and rejected none; rounds 1 (`cff73794-…`) and 2 (`10dee916-…`) led to the two correction rounds above (wave 4 report, outcome table).
  - Accepted with the integration (wave 4 report, finding 4): the F03 register rows for this wave were written by the consolidation from this ticket and the fixtures, not copied from a node proposal, and no verifier read them; the completeness check compared a sample with the fixtures and found them in agreement. ADR 0015's description of `sessions/{pid}.json` and of the probe's times still differs from entry 17 (an owner edit, listed in the wave 4 report).
  - Still open: the unchecked Measurement item above (signed-in mode, Windows Terminal), and the items the wave 4 report lists as not yet measured: busy and idle timing for other submissions, what creates the temporary directory's `claude/`, `waiting` and `/clear` timing, git workspaces and the classic renderer at 80x24, and ignored, binary or large files in a mention.
- 2026-12-07, wave 6 (`c03/w6-c03-git-mentions-timing`, which carries `main` at `8c7c0a5`): entries 26-32, with seven new fixtures under `fixtures/discovery/` (`mention-list-git-commits-120x40`, `git-subfolder-and-worktree-120x40`, `mention-submit-git-changes-120x40`, `classic-renderer-80x24`, `mention-file-kinds-120x40`, `submission-status-timing-120x40` and `panel-and-clear-status-timing-120x40`). No earlier fixture changed. Not yet integrated.
  - Findings:
    - `/clear` wrote no `busy` in either run of entry 32: it changed only `sessionId` and `updatedAt`. The verification of `54a402e` reported `busy` 30.7 ms after `/clear`'s Enter; the case it timed is not in this evidence, so the Timed effects line that cites it is left as that verification's report.
    - A plain prompt, a project command and an agent mention wrote `busy` 132-157 ms after the Enter (entry 31), later than the 36.1-102.8 ms of the 22 file-mention prompts in the same evidence. The cause was not measured.
    - In a linked worktree the comparator wrote its session statistics under the main checkout's project key, not the worktree's (entry 27). Both keys were seeded as trusted, so which one the trust check reads was not isolated.
    - The first prompt after `/clear` sends no session-naming request, and its turn carries the `/clear` caveat, command and empty output. [ADR 0027](../../../docs/adr/0027-record-fork-ancestry-as-the-comparator-does.md) already makes leaving these out a deliberate difference for Ryuzi.
  - Harness: `tools/conpty-capture` and `tools/mock-provider` of this tree, unchanged, built into the probe root; the refusing logger, the session-file watcher and the fixture generator are scratch scripts, kept read-only in the evidence's `driver/` folder.
  - The comparator's hash matched before the first probe and after the last.
  - The probe root lay outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` between it and the drive root. It was removed after staging, and every process the probes started had exited.
  - The captures were scanned for the account name, the host name, the home path and real-profile markers. Only the host name occurred, in 462 files. It was redacted, and the evidence `REDACTIONS.md` lists the files.
  - Credential Manager held the same 41 target names before and after the runs. The names were compared, and nothing was added or deleted.
  - The [register](../../../plans/compatibility-register.md) was not edited. The proposed F03 text is below, under "Register proposal, wave 6".
  - Still open: the unchecked Measurement item above (signed-in mode, Windows Terminal), and the Unverified items above.
- 2026-12-07, wave 6 correction round (on `c03/w6-c03-git-mentions-timing`, after `4f3e296`). The independent verifier rejected git-subfolder-and-worktree-120x40. Its two `@sec` steps wrote rows with `{runDir}` and `{workspace}` as if they held for any run directory, but the candidates are matches against the absolute paths of the loaded command files and of every folder above them. In the verifier's run directories (`ab3ed384-…`), whose label folder's path held `s`, `e` and `c`, the subfolder list had ten entries and the worktree list seven. The verifier also asked for the same path condition in entry 27.
  - Re-measured in `1bf62380-7bb7-414b-b899-6baf73ebf493`: both launches unchanged, two runs in each of two run-directory forms, plus a launch that read each `@sec` list whole (entry 27). The two runs of each form agreed. Form A reproduced the committed rows. Form B, and the verifier's runs, also listed the matching folders above the command files. A scratch model of the static reading's index and ranking gave every list of the three forms, entries and order.
  - In all eight runs every other row, selection, drawn cursor, file change, profile key and proxy event equals the fixture's.
  - Fixture: the `@sec` steps now compare only rows 36-39. Rows 31-35 are `pathDependentRows`, recorded per form with the whole list and not compared. `staticReading` describes the index and its ranking. A normalization defines `{labelDir}` and says that the other queries' rows hold only for run directories whose paths add no match. The fixture keeps `evidenceId` `c3ff8ec3-…` and cites the new evidence in `coverage`, as the wave 4 correction did.
  - Entry 27 is restated with the same path condition. The register proposal's row cites no `@sec` row and is unchanged.
  - The comparator's hash matched before the first probe, before and after each batch, and after staging.
  - The probe root lay outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` between it and the drive root. This round's label folder was removed after staging, and every process it started had exited.
  - The captures were scanned for the account name, the host name, the home path and real-profile markers. Only the host name occurred, in 148 files. It was redacted, and the evidence `REDACTIONS.md` lists the files.
  - Credential Manager held the same 41 target names before and after the runs. The names were compared, and nothing was added or deleted.
- 2026-12-07, integration under owner delegation: `w6/tip` (`4815842`), which carries `c03/w6-c03-git-mentions-timing` (`07d7b99`) and the [wave 6 report](../waves/w6.md), was merged into `main` with `--no-ff` as `ca04280312e0e9f245c0473e0000f9f914b0beb1`, without conflict; its tree equals `w6/tip`'s. On that commit the root crate passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, and `cargo test --locked -- --ignored --test-threads=1` passes the pseudo-console lanes and the live S6 print lane; both tools pass fmt, Clippy with `-D warnings` and their tests; and all 196 fixtures and 67 clearances parse. The [wave 6 report](../waves/w6.md#integration-and-gates) records the counts.
  - Integrated: entries 26–32, with their 7 new fixtures under `fixtures/discovery/`. The [register](../../../plans/compatibility-register.md) carries the wave 6 proposal below, and the M0 exit cell of the [delivery map](../../../plans/README.md) lists the fixtures.
  - These record the comparator's behavior; they are not a Ryuzi delivery. R1 `ab3ed384-2897-40be-b782-3718f114f33b` at `4f3e296` ran every case once and rejected the `@sec` rows, which the correction round above restated. R2 `a1b55020-4f36-48fe-8c7c-e51a63e4d7d3` at `07d7b99` ran the corrected fixture four times and confirmed it; no commit cited R2 before this one. The other six fixtures rest on R1's single runs and the author's two (wave 6 report, findings 2 and 5).
  - Accepted with the integration (wave 6 report, findings 4 and 5): entry 26 says `esc again to clear` was "gone about 500 ms later", while the fixture says only that it had gone when the rows were read again after the driver's 500 ms reading delay; and R2's run `sub-1` did not meet launch 1's marketplace precondition under load, while the fixture does not say that launch 2's empty proxy events depend on it.
  - Still open: signed-in mode and Windows Terminal, and, before P04 clears them, whether the rows of the integrated `agent-mentions-120x40.json` and `agent-and-resource-mentions-120x40.json` depend on the run directory's letters as the `@sec` rows do (R2's note).
- 2026-12-07, wave 7 (`c03/w7-c03-agent-rows-and-menu-keys`, from `main` at `b04ea3c`): entries 33-39, in commits `e7fc60e` (entry 33), `00c0ba0` (entries 34 and 35), `99957ec` (entries 36-38), `de0caff` (entry 39) and the commit that adds this comment. Not yet integrated.
  - New fixtures under `fixtures/discovery/` (12):
    - `warmup-marketplace-record-120x40`;
    - `mention-list-git-commits-80x24` and `classic-renderer-panels-80x24`;
    - `menu-keys-120x40`, `menu-keys-80x24`, `mention-keys-120x40` and `mention-keys-80x24`;
    - `contributed-commands-120x40` and `contributed-commands-80x24`;
    - `menu-and-mention-list-70x24`, `menu-and-mention-list-60x20` and `menu-and-mention-list-40x20`.
  - Changed fixtures:
    - `agent-mentions-120x40` and `agent-and-resource-mentions-120x40` are restated on `17180a8e-1c4a-4563-89ec-f5dec817ec99` (entry 33).
    - The warm-up condition now states the marketplace precondition (entry 34) in nine fixtures: those two, `classic-renderer-80x24`, `git-subfolder-and-worktree-120x40`, `mention-file-kinds-120x40`, `mention-list-git-commits-120x40`, `mention-submit-git-changes-120x40`, `panel-and-clear-status-timing-120x40` and `submission-status-timing-120x40`.
  - Findings:
    - The agent and resource rows depend on the run directory, as the `@sec` rows do (entry 33). This answers the question left open above.
      - Every row that shows an absolute path changes with the run directory's name.
      - When the run directory's name holds `archive`, `@archive` then Down selects the run directory, and the resource submission becomes a folder mention.
    - The measured launches' empty `proxyEvents` depend on launch 1's marketplace record; their screens do not (entry 34). The nine fixtures now state this precondition, which the wave 6 report's finding 5 found missing. In the four runs with every logical processor busy, the record still came before the Ctrl+C, with 0.44-3.22 s to spare. R2's run `sub-1` shows that a loaded machine can miss it.
    - With git on `PATH`, the marketplace clone falls back to SSH, which does not use `HTTPS_PROXY` (entry 34). Earlier git runs had no SSH stub: entry 16's git case, entries 26-28 and 30, and R2. Whether their ssh connected is unverified, and their captures were not touched.
    - Command clashes (entry 38):
      - a user command named like a bundled skill replaces it;
      - one named like a built-in command is listed beside it, first, and runs instead of it;
      - a user command and a user skill of one name make one entry, and the skill runs.
    - At 40x20 the menu cuts nine names from the left to 14 cells, and the dynamic workflow's name to 12 (entry 39).
  - Harness:
    - `tools/conpty-capture` and `tools/mock-provider` of this tree, unchanged, built into the probe root;
    - scratch scripts, kept read-only in each evidence's `driver/` folder: the refusing logger on 127.0.0.1:19110, the session-file watcher, the load monitor, the busy loop, the SSH stub and the fixture writers.

    Each fixture writer checked every compared value against both runs of each form and stopped at any difference.
  - The comparator's hash matched before the first probe, before and after each batch (`batch1.log` to `batch4.log` in the evidence), and after the last probe.
  - Probe root:
    - It lay outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` between it and the drive root. This was checked before each batch.
    - Every run used a scrubbed environment and its own profile, home, temporary and workspace directories.
    - Its run directories were removed after staging, and every process the probes started had exited.
  - The captures were scanned for the account name, the host name, the home path and real-profile markers. Only the host name occurred, and it was redacted. Each evidence's `REDACTIONS.md` lists the files:
    - `17180a8e-…`: 264 files;
    - `43c5b924-…`: 229 files;
    - `3278d8a6-…`: 228 files;
    - `886615d9-…`: 72 files.
  - Credential Manager held the same 41 target names before and after the runs. Only the names were compared; nothing was added or deleted.
  - No Rust code changed, and no test reads `fixtures/discovery/`. All 208 fixtures under `fixtures/` parse as JSON.
  - The [register](../../../plans/compatibility-register.md) was not edited. The proposed F03 text is below, under "Register proposal, wave 7".
  - Still open:
    - the unchecked Measurement item above (signed-in mode, Windows Terminal);
    - the Unverified items above.
- 2026-12-07, wave 7 correction round (on `c03/w7-c03-agent-rows-and-menu-keys`, after `8ad1c74`). The independent verification `19920cd3-86f3-469e-bf16-31519860ba15` of `8ad1c74` rejected six fixtures and raised five wording points. The fixes are in `c30157d` (entries 33 and 36-38, and the wording points) and in the commit that adds this comment (entry 34).
  - Measured again ([probe conditions](#probe-conditions-for-the-wave-7-correction-round)):
    - menu-keys and mention-keys at 120x40 and 80x24, in `58b2db97-a7b8-4563-a674-0e0b96ce9fe3` (`k120-1`, `k120-2`, `k80-1`, `k80-2`), with End before every draft clear. Both runs of each size agree with each other, with `3278d8a6-…` and with the verifier's run `k120`, which pressed End before its clears. The step-input normalization now says End, then Backspace (entries 36 and 37).
    - The exit write at 80x24: every 80x24 run of `58b2db97-…` and of `3278d8a6-…` shows `.claude.json` modified after the Ctrl+C of each measured launch, as the verifier saw in launches 2-5 of the contributed-commands case. menu-keys-80x24, mention-keys-80x24 and contributed-commands-80x24 now list `modified .claude.json (the exit write)` in each measured launch's exit step and files, as their normalization says. contributed-commands-80x24 now rests on `58b2db97-…` (`c80-1`, `c80-2`); its rows, selections and requests are unchanged (entry 38).
    - warmup-marketplace-record-120x40, in `6f5815a0-889b-4893-b896-d60a936e710e` (`late` and `early`, two runs per repository). The runs agree with each other and with the verifier's observation. The short case is replaced by the `late` and `early` cases, and the fixture states the timed rule (entry 34).
  - Wording points:
    1. Entry 38 counts 87 entries with 86 names: `/help` is listed twice, and the 87th Down returns to `/add-dir`.
    2. In the register proposal, `@probe-ag` lists the run directory third (row 33) and the agent file's absolute path sixth.
    3. Entry 34 and the register proposal give the quiet record as 0.63-0.79 s; 0.591 s was a short run's.
    4. mention-list-git-commits-80x24 names row 19 as the timed row (the terminal height minus 5, as in slash-menu-80x24), listed only when a list row holds it.
    5. `runDirForms.A` of agent-and-resource-mentions-120x40 covers every folder down to `{workspace}\.claude\agents\` (verifier run `km1`). Entry 33 and the register proposal's Limit cell say so.
  - Also fixed:
    - `runDirForms.A` of agent-mentions-120x40 states the same condition for its two `agents\` folders.
    - The summaries of both agent fixtures repeated a clause, added on this branch; the repeat is removed.
    - The warm-up condition of mention-list-git-commits-80x24 said the record came "about 0.7 s" after the first frame. It now gives the observed 595 and 832 ms of `g80-1` and `g80-2` (`43c5b924-…`), before their Ctrl+C at 8450 and 8459 ms.
  - Not changed: the README of `43c5b924-…` still gives the quiet record as 0.59-0.79 s. This round did not create that directory, so it was left as it is.
  - Harness: wave 7's driver in a new label folder of the same probe root, with End before every draft clear of the keys case and the `late` and `early` first launches; `tools/conpty-capture` and `tools/mock-provider` of this tree, unchanged, built into the probe root. The fixture writers changed only in wording and in listing the exit write at 80x24. Run on the `3278d8a6-…` captures, they give the same four key fixtures (0 differences), and contributed-commands-80x24 differs only in the observed first-input time in its coverage.
  - The comparator's hash matched before the first probe, before and after each batch (`batch1.log` and `batch2.log` in the evidence), and after the last probe.
  - Probe root: outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` between it and the drive root, checked before each batch. Every run used a scrubbed environment and its own profile, home, temporary and workspace directories. The run directories were removed after staging, and every process the probes started had exited.
  - The captures were scanned for the account name, the host name, the home path and real-profile markers. Only the host name occurred, and it was redacted; each evidence's `REDACTIONS.md` lists the files: `58b2db97-…` 156, `6f5815a0-…` 100.
  - Credential Manager held the same 41 target names before and after the runs. Only the names were compared; nothing was added or deleted.
  - No Rust code changed. All 208 fixtures under `fixtures/` parse as JSON. The register was not edited; the wave 7 proposal below carries the corrections.
- 2026-12-07, wave 7 second correction round (on `c03/w7-c03-agent-rows-and-menu-keys`, after `2032e8c`). The independent verification `eb2327ce-f2be-4349-8404-4464032e13d3` of `2032e8c` rejected mention-keys-80x24 and contributed-commands-80x24 and found no hygiene issue. Their exit steps listed `.claude.json`'s exit write but not the session transcript's write after the Ctrl+C. The fix is in the commit that adds this comment.
  - Measured again ([probe conditions](#probe-conditions-for-the-wave-7-second-correction-round)) in `48cf3cee-9df3-475a-a62b-b6adf3b0b202` (`k80-1`, `k80-2`, `c80-1`, `c80-2`):
    - In every run, the Ctrl+C step of launch 3 of the keys case and of launches 3-5 of the contributed-commands case modified `.claude.json` and the session transcript. Its other changes were the session files' removal, which the normalizations leave out.
    - Launch 2 of either case modified `.claude.json` alone, apart from the session files and a `.claude.json` backup, which the normalizations also leave out.
    - This agrees with the verifier's runs and with every 80x24 run of `58b2db97-…` and `3278d8a6-…`.
    - The transcript write appends two `cost-state` records and keeps the earlier lines. This held in the 8 matching launches of `48cf3cee-…` and the 16 of the two earlier evidences (record types only, read from the copies conpty-capture keeps).
  - Fixtures:
    - mention-keys-80x24: step 33 lists `modified .claude.json (the exit write)` and `modified projects/{projectKey}/{sessionId}.jsonl` (entry 37).
    - contributed-commands-80x24: the exit steps of launches 3-5 (`launches[1]` step 5, `launches[2]` step 2, `launches[3]` step 2) list the same two changes. Launch 2's exit step keeps the exit write alone (entry 38).
    - Both now rest on `48cf3cee-…`, with `58b2db97-…` and `3278d8a6-…` as `earlierEvidence`. Apart from the evidence fields and the coverage's sentence on them, nothing else changed: every row, selection, drawn cursor, hint, exit status, request and proxy event agrees.
    - menu-keys-80x24 was not rejected and is unchanged. Its exit step holds the exit write alone in all three evidences, and the new runs give the same fixture apart from the evidence fields and the coverage's sentence on them.
  - Writers: the wave 7 writers now read each exit step's list from the runs: every change the file lists keep, from the Ctrl+C on. They stop if the runs differ, if the exit write is missing, or if an exit-step change is missing from the launch's files. On the 80x24 runs of `58b2db97-…` they give the same three fixtures as on the new runs (0 differences). On those of `3278d8a6-…` only the observed first-input time in contributed-commands-80x24's coverage differs. On the staged, redacted captures they give the same fixtures again.
  - Harness: the first correction round's driver in a new label folder of the same probe root, its cases unchanged. `tools/conpty-capture` and `tools/mock-provider` of this tree, unchanged, were built into the probe root with `--locked`. The refusing logger listened on 127.0.0.1:19110 and the mock answered `ok`.
  - The comparator's hash matched before the first probe, before and after the batch (`batch1.log` in the evidence), and after the last probe.
  - Probe root: outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` between it and the drive root, checked before the batch. Every run used a scrubbed environment and its own profile, home, temporary and workspace directories. The label folder was removed after staging, and every process the probes started had exited.
  - The captures were scanned for the account name, the host name, the home path and real-profile markers. Only the host name occurred, and it was redacted in 114 files (`REDACTIONS.md`); a second scan found nothing. The evidence holds 400 files.
  - Credential Manager held the same 41 target names before and after the runs. Only the names were compared; nothing was added or deleted.
  - No Rust code changed. All 208 fixtures under `fixtures/` parse as JSON, and the two changed ones round-trip through `json.dump(indent=1)`. The register was not edited; the wave 7 proposal below names the new evidence.
- 2026-12-08, integration under owner delegation: `w7/tip` (`be34837`), which carries `c03/w7-c03-agent-rows-and-menu-keys` (`1e3b301`) and the [wave 7 report](../waves/w7.md), was merged into `main` with `--no-ff` as `219958a52c8e7c2fbb5ae152d305de3462b49396`, without conflict; its tree equals `w7/tip`'s. On that commit the root crate passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, and `cargo test --locked --no-fail-fast -- --ignored --test-threads=1` passes all 63 ignored tests, the pseudo-console lanes and the live S6 print lane; the three tools pass fmt, Clippy with `-D warnings` and their tests; and all 277 fixtures and 99 clearances parse. The [wave 7 report](../waves/w7.md#integration-and-gates) records the counts.
  - Integrated: entries 33–39 above, with their 12 new fixtures under `fixtures/discovery/` and the 9 earlier discovery fixtures this wave amended. The [register](../../../plans/compatibility-register.md) carries the wave 7 register proposal below, and the M0 exit cell of the [delivery map](../../../plans/README.md) lists the fixtures.
  - These record the comparator's behavior; they are not a Ryuzi delivery. `19920cd3-86f3-469e-bf16-31519860ba15` at `8ad1c74` rejected six fixtures and `eb2327ce-f2be-4349-8404-4464032e13d3` at `2032e8c` rejected two (comments above). The final round, `verify-c03-r3` (`b16bcc1e-6487-442f-9b2a-f9d80a1d0ac1`), checked `1e3b301`: it reproduced mention-keys-80x24 and contributed-commands-80x24 from scratch with its own driver, compared menu-keys-80x24's launch with its fixture too, and passed; its negative control flagged the round-2 versions. No commit cited it before this one (wave 7 report, outcome table and finding 2).
  - P04 was built without these fixtures and never compared with them ([ticket 19](19-discover-and-dismiss-a-command-or-mention.md)). Whether M1 needs them is D29 (Open decisions in the delivery map).
  - Carried over from ticket 19, as its Spec review asked: P04's queue for C03 is now the last Measurement item above (wave 7 report, frontier item 5).
  - Still open: the unchecked Measurement items above (signed-in mode, Windows Terminal, P04's queue).
- 2026-12-08, owner rulings under delegation:
  - [ADR 0032](../../../docs/adr/0032-close-p04s-m1-scope-in-the-default-renderer.md) settles D29. M1 needs entries 33 and 36–39 and the 80x24 git list of entry 35, compared with P04 in the default renderer. The classic panels of entry 35 move to a later P04 cycle under [P50](64-close-the-release-scope-against-evidence.md), and the warm-up marketplace record (entry 34) is not M1.
  - [ADR 0038](../../../docs/adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md) settles D35, so the queued hidden built-ins item no longer depends on it, and it now covers their Enter too.
  - Finding 3: the [register](../../../plans/compatibility-register.md#from-inventory-to-verified-behavior)'s network note records that comparator runs with git on `PATH` before wave 8 may have attempted `ssh git@github.com` outside the refusing proxy (unverified). From wave 8 every such run sets `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0` and a logging `GIT_SSH_COMMAND` stub.
- 2026-12-08, wave 8 characterization of P04's queue (on `c03/w8-c03-p04-menu-queue`, from `36a5cc9`): entries 40-47 ([probe conditions](#probe-conditions-for-entries-40-47)), against the pinned 2.1.337 comparator only.
  - Batches, each collected, scanned and committed before the next started:
    - `712e701`: entries 40 and 47, evidence `a0920dbf-753d-4c1a-88e9-9ffa6f41bf00`, 8 fixtures;
    - `776827b`: entries 41, 42 and 43, evidence `cc10048e-9c91-40ed-97b7-9f74f472ee06`, 4 fixtures;
    - `f51e67b`: entries 44, 45 and 46, evidence `1ca81cb8-f3e9-4886-a334-a3dd9ed7ddf8`, 5 fixtures.
  - Every case ran twice, each run in a fresh run directory. The fixture writers checked every listed row, drawn cursor, history line, exit status, file change, mock request and proxy event against both runs and stopped at any difference; all agreed, so all eight entries are characterized. Blocked: Enter on `/heapdump` (entry 46), never run because its dump-folder search can reach folders outside the profile and the probe root.
  - Run again on each evidence's staged, redacted captures, the writers gave byte-identical fixtures (batch 1's with the driver copy in `a0920dbf-…`). Batch 3's writers give batch 2's fixtures unchanged.
  - The comparator's hash matched before and after each run list (`batch*.log` in each evidence): `a0920dbf-…` 10:43:41 and 11:05:13 (two lists), `cc10048e-…` 11:16:28 and 11:43:07, `1ca81cb8-…` 11:52:27 and 12:54:06 (two lists), and again at 13:00:49 after the last probe.
  - Probe root: outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` between it and the drive root, checked before each batch and by the driver before every launch. Every run used a scrubbed environment and its own profile, home, temporary and workspace directories. The label folder was removed after the last batch was staged, and every process the probes started had exited.
  - Network: the refusing logger on 127.0.0.1:19150 refused one `CONNECT downloads.claude.ai:443` in each warm-up launch (16, 8 and 12 launches) and received no connection in the measured launches. No other port in 19000-19999 was bound. git was never on `PATH`; the git egress guard was set in every launch, and no stub log was written, so there are no SSH stub lines to report.
  - The captures were scanned for the account name, the host name, the home path and real-profile markers. Only the host name occurred, and it was redacted (`REDACTIONS.md`): `a0920dbf-…` 190 files, `cc10048e-…` 225, `1ca81cb8-…` 276. A second scan found only the evidence root's own path in the driver copy (`driver/stage.py`), which is not profile content.
  - Credential Manager held the same 41 target names before and after the runs. Only the names were compared; nothing was added or deleted.
  - No Rust code or tool changed. All 294 fixtures under `fixtures/` parse as JSON.
  - The [register](../../../plans/compatibility-register.md) was not edited. The proposed F03 text is below, under "Register proposal, wave 8".
  - Still open: the unchecked Measurement item above (signed-in mode, Windows Terminal), Enter on `/heapdump`, and the Unverified items above.
- 2026-12-08, wave 8 correction round (on `c03/w8-c03-p04-menu-queue`, after `8e3d6a7`). The independent verification `c4253ed0-221d-446d-9ced-51bc61844dc9` of `8e3d6a7` rejected menu-window-and-long-names-120x40 and menu-window-and-long-names-80x24 on wording, and found no hygiene issue. Every observed value reproduced in its runs. The defect was the `windowModel` text: its first loop never added the rows kept above the selection to B. The fix is in the commit that adds this comment.
  - Check before the edit: `driver/check_model.py` in `c2f96453-…` implements the `windowModel` text literally and compares it with every window the fixtures record.
    - The committed text gives a wrong window at 80 of 81 walk positions in launch 2 and 80 of 82 in launch 3 at 120x40, and at 72 of 81 and 73 of 82 at 80x24, as the verifier found.
    - With `B += h[k]` in the first loop, it gives every recorded window: 84 positions in launch 2 and 85 in launch 3, the open menu, Up and Down included.
    - The corrected text equals the writers' `mlib.fs_window` at 307,870 random positions (`driver/equiv.py`).
  - Measured again ([probe conditions](#probe-conditions-for-the-wave-8-correction-round)) in `c2f96453-4693-4139-b164-752fab9c2dde`. Both runs of each size agree with each other, with `a0920dbf-…` and with the verifier's observation on every listed row, drawn cursor, selection, window, entry, entry row count, description column (38 and 52 at 120x40, 36 at 80x24), `filledFromAbove` position, file change, mock request and proxy event. The window model matched every position of both walks in all four runs, and the composer was empty after each of the 28 draft clears.
  - Fixtures (entry 40):
    - Both now rest on `c2f96453-…`, with `a0920dbf-…` as `earlierEvidence`, and state the corrected `windowModel`. The text also names A, the rows kept above, and bounds H by N+5 and the number of entries.
    - Nothing else changed apart from the evidence fields, the measured port in the first condition (19151) and the coverage's sentence on the earlier evidence.
    - Run on `a0920dbf-…`'s captures, the same writer differs from the committed fixtures only in the port and `windowModel` (`driver/jdiff.py`). Run again on the staged, redacted captures of `c2f96453-…`, it gives byte-identical fixtures.
  - Not changed: entry 47's fixtures, which also rest on `a0920dbf-…` and state their classic window rule in words, and the README of `a0920dbf-…`, which this round did not create.
  - Harness: the driver kept in `a0920dbf-…/driver/`, retargeted to a new label folder of the same probe root and to 127.0.0.1:19151. `tools/conpty-capture` and `tools/mock-provider` of this tree, unchanged, were built into the probe root with `--locked`. The mock answered `ok`. No pseudo-console run compared millisecond bounds, so the serial lock was not taken.
  - The comparator's hash matched before the first probe (13:51:41), before and after the run list (`batch1.log`: 13:52:07 and 13:58:44), and after the last probe (14:00:18).
  - Probe root: outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` between it and the drive root, checked before the batch and by the driver before every launch. Every run used a scrubbed environment and its own profile, home, temporary and workspace directories. The label folder was removed after staging, and every process the probes started had exited.
  - Network: the refusing logger on 127.0.0.1:19151 refused one `CONNECT downloads.claude.ai:443` in each of the four warm-up launches and received no connection in the measured launches. This round bound no other port in 19000-19999; the mock and the watcher took ports the system chose (from 49152 up). git was never on `PATH`. The git egress guard was set in every launch and no stub log was written, so there are no SSH stub lines to report.
  - The captures were scanned for the account name, the host name, the home path and real-profile markers. Only the host name occurred, and it was redacted in 76 files (`REDACTIONS.md`); a second scan found nothing. The marker list was deleted after each scan.
  - Credential Manager held the same 41 target names before and after the runs. Only the names were compared; nothing was added or deleted.
  - No Rust code or tool changed. All 294 fixtures under `fixtures/` parse as JSON. The register was not edited; the wave 8 proposal below names the new evidence.
- 2026-12-09, integration under owner delegation: `w8/tip` (`a41f2c2`), which carries `c03/w8-c03-p04-menu-queue` (`38403c9`) and the [wave 8 report](../waves/w8.md), was merged into `main` with `--no-ff` as `9c4db3c8622ab4c308591b19f98aa1d935fd07ad`, without conflict; its tree equals `w8/tip`'s. On that commit the root crate passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, and `cargo test --locked --no-fail-fast -- --ignored --test-threads=1` passes all 77 ignored tests, the pseudo-console lanes and the live S6 print lane; the three tools pass fmt, Clippy with `-D warnings` and their tests; and all 352 fixtures and 112 clearances parse. The [wave 8 report](../waves/w8.md#integration-and-gates) records the counts.
  - Integrated: entries 40–47, with their 17 new fixtures under `fixtures/discovery/`; entry 46 without Enter on `/heapdump`, which was never run. The [register](../../../plans/compatibility-register.md) carries the wave 8 proposal below, and the M0 exit cell of the [delivery map](../../../plans/README.md) lists the fixtures.
  - These record the comparator's behavior; they are not a Ryuzi delivery. Round 1, `c4253ed0-221d-446d-9ced-51bc61844dc9` at `8e3d6a7`, rejected entry 40's two fixtures on the wording of their `windowModel`, measured again in `c2f96453-4693-4139-b164-752fab9c2dde` (comment above). The final round, `86d1d038-c9b1-4854-8bd2-1d25f206dd99`, checked `38403c9` and confirmed them. No commit cited it before this one (wave 8 report, outcome table and finding 2).
  - P04 was not compared with these wave 8 fixtures: its M1 scope rests on wave 7's entries 33 and 36–39 and the 80x24 git list of entry 35 ([ADR 0032](../../../docs/adr/0032-close-p04s-m1-scope-in-the-default-renderer.md)), and it is integrated in the same merge ([ticket 19](19-discover-and-dismiss-a-command-or-mention.md)).
  - Carried over (wave 8 report, finding 10): P04's and P03's wave 8 items for C03 are now the last unchecked Measurement item above.
  - Still open: the unchecked Measurement items above (signed-in mode, Windows Terminal, the wave 8 queue) and Enter on `/heapdump`.

### Register proposal, wave 6

The text below is proposed for `plans/compatibility-register.md`, for the consolidation to apply. Its links are written relative to `plans/`. Every claim in it comes from entries 26-32 and their fixtures.

````markdown
Proposed F03 text for `plans/compatibility-register.md` (C03 wave 6, evidence `c3ff8ec3-55f6-42c6-908e-29faab9a00b8`). Insert the block below after the wave 4 evidence paragraph, and replace the four existing rows named after it.

New block, after "Evidence (wave 4): …":

**F03 entries characterized in wave 6:** the @ list and a submitted mention in git repositories with commits, from a repository subfolder and in a linked worktree; the classic renderer at 80x24; mention file kinds; and the session-file status rewrites for more submissions, for panels and for `/clear`. Every case ran twice in conpty-capture on conhost, at 120x40 unless a row says 80x24, under a probe root outside the account's home directory with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` in any ancestor. Onboarding and folder trust were seeded in the profile instead of run. The first launch of each run was an idle warm-up, whose plugin-marketplace attempt the refusing proxy logger answered with 403; no measured launch opened a proxy connection. Every run supplied a dummy `sk-ant-api03-` key, with `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_SMALL_FAST_MODEL` and `ANTHROPIC_DEFAULT_HAIKU_MODEL` unset, and submissions went to the loopback mock. Git for Windows was on `PATH` only where a row says git; the probe made its repositories with a run-local home and `GIT_CONFIG_NOSYSTEM=1`. A probe watcher polled the profile and the temporary directory's `claude/` tree about once a millisecond in every launch; times count from the composer's first frame or the named key.

| Invocation | Observation | Limit |
| --- | --- | --- |
| [@ list in a repository with commits](../fixtures/discovery/mention-list-git-commits-120x40.json) | With git on `PATH`, two commits and a clean tree, every row, selection and drawn cursor equals that of an uncommitted repository with the same files. The bare `@` lists the top level from disk, `.git\` and the ignored file included. `@sec` offers nothing. `@app` lists `src/app\`, `src/app/main.rs` and `src/app/util.rs` in git's sorted order. Tab inserts the longest common prefix `src/app` and keeps the list open. On `@src` with `src\` selected, the prefix is no longer than the query, so Tab inserts `src\` and closes the list. No request. | Submodules and `respectGitignore: false` are unmeasured. |
| [Repository subfolder and linked worktree](../fixtures/discovery/git-subfolder-and-worktree-120x40.json) | From a subfolder, the bare `@` lists the subfolder from disk. A query lists the repository's tracked files relative to the launch folder, with backslashes (`..\README.md`, `deep\leaf.rs`, `..\src\app\main.rs`), and does not offer the ignored file. Commands in both the repository root's and the subfolder's `.claude/commands/` are offered with ` (project)`. In a linked worktree, whose `.git` is a file, `.git` is listed without `\`, queries give git's own `/` paths as at a repository root, and the worktree's project command loads. The comparator wrote session statistics under the repository root's project key from the subfolder, and under the main checkout's key from the worktree; the worktree's own key kept only the seed. | Which key the trust check reads for a worktree, a submitted mention from either folder, nested repositories and submodules are unmeasured. |
| [Submitted mention with uncommitted changes](../fixtures/discovery/mention-submit-git-changes-120x40.json) | An untracked file is offered. After submit, `⎿  Read README.md (4 lines)` and the Read result hold the working tree's content, the uncommitted line included. The git status context gives the current branch, main branch `main`, the git user (`user.name`; the line is absent when it is unset), the `git status --short` lines (` M`, `??`) and `git log --oneline -n 5`, newest first. | More than five commits, a long status, staged changes, a detached HEAD and a repository with a remote are unmeasured. |
| [Classic renderer, 80x24](../fixtures/discovery/classic-renderer-80x24.json) | The menu replaces the footer below the composer: 11 entry rows, then an indicator row (`↑ a more`, `↓ b more`). It lists 78 entries, those of the fullscreen menu without `/scroll-speed`, with descriptions at column 32. Unselected descriptions are cut to end at cell 77 with `…`; the selected one wraps onto a second row (33 entries do). The window's top is the selected index minus 5, clamped (minus 9 at 120x40); this held at all 83 positions of each run. `/he` gives the ten matches with no indicator row, and Tab completes `/help ` with `[command]`. The @ list uses rows 8-19 with agents at column 34; Tab on `@src` completes `@src\` and keeps the list open. No request. | Panels, submissions and `/tui` switching in the classic renderer at 80x24 are unmeasured. |
| [Mention file kinds](../fixtures/discovery/mention-file-kinds-120x40.json) | Each kind is offered in the list, except that in git a query does not offer the ignored file. An ignored file typed in full is read and attached, in git and outside it. A binary file is not attached, and nothing says so. A file over 262144 bytes is not read: the transcript shows `⎿  Referenced big.txt (not read: too large, 293KB)`, and a system-role note names its path and size. An empty file is read, and the result holds the comparator's empty-file warning. A directory is listed with a Bash `ls` call. | A file between Read's token and byte limits, images, PDFs and symbolic links are unmeasured. |
| [Status for other submissions](../fixtures/discovery/submission-status-timing-120x40.json) (`sessionTimeline`) | A plain prompt, a project command and an agent mention rewrite `sessions/{pid}.json` with `busy` after the Enter and `idle` when the turn ends. `/help` writes `waiting` (`dialog open`) and then `idle`, never `busy`. Observed in `c3ff8ec3-…`, from the Enter: `busy` 132-157 ms and `idle` 179-216 ms; `/help`'s `waiting` 44-47 ms, and `idle` 70-79 ms after the Esc. File-mention prompts in the same evidence wrote `busy` 36.1-102.8 ms after the Enter. | Observed, not compared ([ADR 0015](../docs/adr/0015-compare-persistent-files-not-transient-ones.md)); the ranges are not bounds. What delays `busy` for these submissions was not measured. |
| [Panels and `/clear`](../fixtures/discovery/panel-and-clear-status-timing-120x40.json) (`sessionTimeline`, `stepFiles`) | `/help` and `/model` write `waiting` (`dialog open`) when they open and `idle` on Esc. `/clear` writes neither `busy` nor `waiting`. One rewrite changes `sessionId` and `updatedAt` 18-23 ms after its Enter, and a new transcript file is added. The first prompt after `/clear` sends no naming request. Its turn carries the `/clear` caveat, command and empty output before the prompt; Ryuzi leaves these out ([ADR 0027](../docs/adr/0027-record-fork-ancestry-as-the-comparator-does.md)). | Observed, not compared (ADR 0015). The verification of `54a402e` reported `busy` 30.7 ms after `/clear`'s Enter; none was written here. Other panels, `/clear` during a turn and the classic renderer are unmeasured. |

Evidence (wave 6): `c3ff8ec3-55f6-42c6-908e-29faab9a00b8` for all seven rows. Open: a profile signed in to an account (blocked: no authorized account); Windows Terminal itself belongs to [P50](../.scratch/full-product/issues/64-close-the-release-scope-against-evidence.md). These are comparator observations, not verification of a Ryuzi binary.

Replacement rows (same Invocation and Observation cells; only the Limit cell changes):

| [A submitted @ file mention](../fixtures/discovery/mention-submit-120x40.json) | Outside a git repository the bare `@` lists the top level from disk, a query also offers the ignored file, and nested paths use backslashes. In a repository the ignored file is never offered and nested paths use `/`. Tab replaces the query with the longest common prefix of the suggestions. After submit the transcript shows `⎿  Read README.md (3 lines)`. After a session-naming request, the turn sends the file as a Read call and its numbered result, then in git a git status reminder, then the prompt as typed. | Directories, line ranges, paths with spaces and files outside the workspace are in the wave 4 rows. Ignored, binary, large and empty files, and a repository with commits and uncommitted changes, are in the wave 6 rows. |

| [Session files](../fixtures/discovery/slash-menu-120x40.json) (`sessionFiles`) | In the fullscreen renderer, `sessions/{pid}.{hash}.key` is written before the first screen. It goes through a temporary file renamed within 5 ms and is not rewritten. `sessions/{pid}.json` is created without a status before the composer's first frame, first launches included, and rewritten with status `idle` shortly after it. In the classic renderer the composer is drawn first; the JSON file is created after the frame and rewritten with `idle` after that. Later rewrites: `busy` after a submission's Enter and `idle` when the command or turn ends; `waiting` (`dialog open`) and `idle` around a panel; a new session ID on `/clear`; the name on `/rename`. Both files are removed at exit, before `.claude.json`'s exit write. Observed ranges in the 64 processes of `5efc55bc-…`: key file 127-230 ms before the composer's first frame in a relaunch and 50-63 ms before the theme picker's in a first launch; creation 95-171 ms before the frame and `idle` 19-54 ms after it; in the classic renderer, creation 36-38 ms and `idle` 60-62 ms after the frame; `busy` 35-65 ms after the Enter of a prompt with a file mention, `/rename` or `/tui classic`. | Observed, not compared ([ADR 0015](../docs/adr/0015-compare-persistent-files-not-transient-ones.md)). The ranges are not bounds: an independent check of 50 more processes saw values up to about 40 ms outside them, with the same order (for example `busy` 98.5-104.7 ms after an agent-mention or project-command submission). Wave 6 timed a plain prompt, a project command, an agent mention, `/help`, `/model` and `/clear` with the watcher (wave 6 rows); in it, `/clear` wrote no `busy`. ADR 0015's "added once a launch reaches the composer, rewritten twice in its first second" was not reproduced: the two start-up writes are the creation and one rewrite. A forced kill leaves both files (F02). |

| [Command menu, 80x24](../fixtures/discovery/slash-menu-80x24.json) | The menu uses rows 15-19, above the composer's top rule on row 20; the composer is on row 21 and the footer on row 23. It holds the 79 entries of 120x40 in the same order, with descriptions at column 32 in cells 32-77. A longer description wraps at a word boundary onto a second row; one longer than two rows is cut with `…`, and 33 entries take two rows. The five-row window rule holds; a two-row entry that does not fit is left out, and the window is drawn bottom-aligned. `/he` gives the ten matches of 120x40. `esc again to clear` sits on row 19, ending at cell 77. Exit 0 with the main screen empty; no request. | Built-in commands and bundled skills only. Contributed commands that push the column past 32 and a git workspace at 80x24 are unmeasured. The classic renderer at 80x24 is in the wave 6 rows. |

| [Submitted @ mention breadth](../fixtures/discovery/mention-breadth-120x40.json) | A directory: Enter inserts `@src\` and a space; the transcript shows `⎿  Listed directory src\`, and the turn carries a Bash `ls` call with the directory's own entries, sorted, without recursion. `@notes.txt#L2-4` is read with offset 2 and limit 3, and the result keeps the lines' own numbers. A path with spaces is inserted as `@"my notes.txt"` and read by its unquoted absolute path. `@..\outside.txt` is read with no prompt. Each submission sends the session-naming request to `claude-haiku-5-5` (key-form row), then the turn to `claude-opus-5-5` with 15 tools and a trailing `system`-role environment block. | Outside git only. Ignored, binary, large and empty files are in the wave 6 rows. A directory with many entries, a range past the end of a file, the `#L5` form and a path that permissions deny are unmeasured. |
````

### Register proposal, wave 7

The text below is proposed for `plans/compatibility-register.md`, for the consolidation to apply. Its links are written relative to `plans/`. Every claim in it comes from entries 33-39 and their fixtures, or from the register rows it names.

````markdown
Proposed F03 text for `plans/compatibility-register.md` (C03 wave 7, evidence `17180a8e-…`, `43c5b924-…`, `3278d8a6-…`, `886615d9-…`, `58b2db97-…`, `6f5815a0-…` and `48cf3cee-…`; full IDs in the evidence paragraph). Insert the block below after the wave 6 evidence paragraph, and replace the seven existing rows named after it.

New block, after "Evidence (wave 6): …":

**F03 entries characterized in wave 7:**

- the run-directory dependence of the agent and resource rows;
- the warm-up launch's plugin-marketplace record;
- at 80x24, the @ list in a repository with commits, and the classic renderer's panels and submissions;
- the menu and @ list keys;
- contributed command clashes, invalid front matter and subfolders of the profile's `commands/`;
- the menu and the @ list at 70x24, 60x20 and 40x20.

Every case ran at least twice in conpty-capture on conhost, at the size its row names from the first launch on.

- The probe root lay outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` in any ancestor.
- Onboarding and folder trust were seeded. The first launch of each run was wave 6's idle warm-up. The marketplace row varies it, and in the resource-mention case it also approved the workspace MCP server.
- Every run supplied a dummy `sk-ant-api03-` key, with `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_SMALL_FAST_MODEL` and `ANTHROPIC_DEFAULT_HAIKU_MODEL` unset. Submissions went to the loopback mock, which answers `ok`.
- The refusing proxy logger answered every proxy connection with 403.
- Git for Windows was on `PATH` only where a row says git. There, `GIT_SSH_COMMAND` named a stub that logs its arguments and exits 255.
- The session-file watcher and a load monitor ran in every launch. Other probes ran on the machine at the same time.

| Invocation | Observation | Limit |
| --- | --- | --- |
| Run-directory dependence ([agents](../fixtures/discovery/agent-mentions-120x40.json), [agent and resource mentions](../fixtures/discovery/agent-and-resource-mentions-120x40.json)) | Each case ran in three run-directory forms: A, whose path holds no query's letters in order; B, whose run directory's name holds every query; and C, B's name one character longer. Every @ row that shows an absolute path depends on the form. Form A reproduces the committed agent rows. In forms B and C, `@shared` lists the run directory itself, `@no-desc` adds it and the folders that lead to the loaded agent files, and `@probe-ag` lists the run directory third (row 33, after the relative agent file and the agent row) and the agent file's absolute path sixth. Form A lists that path after both resources, where the earlier evidence's run directories (`run-agentres-<n>`) had put it above them. `@archive` offers only the resource in form A. In forms B and C it offers the run directory first, and Down then Enter inserts it, so the submission becomes a folder mention (`⎿  Listed directory ..\`, a Bash `ls` call, no `resources/read`). The agent and resource rows, the description columns (52 and 36), the typed agent mention and its request agreed in all six runs. The merged list shows at most 15 rows. | The fixtures give the path-dependent rows per form (`pathDependentRows`) and do not compare them across forms. Form A needs every folder down to the agent files' folders to lack the query's letters in order: under a label folder that holds `probe` and a later `-`, `{workspace}\.claude\agents\` also matches `@probe-ag` (verification `19920cd3-…`, run `km1`). |
| [Warm-up marketplace record](../fixtures/discovery/warmup-marketplace-record-120x40.json) | With seeded onboarding, every first launch tried to install the official plugin marketplace: `CONNECT downloads.claude.ai:443`, then with git on `PATH` `CONNECT github.com:443` and two SSH commands for `git@github.com` (`-G …`, then `git-upload-pack 'anthropics/claude-plugins-official.git'`). With all of them refused, `.claude.json` recorded fail reason `unknown`, retry count 1 and a next retry 7,200,000 ms after the attempt; without git the record says `git_unavailable`. The first launch records only if its Ctrl+C comes after the record. In the 16 runs where it did, the second launch opened no proxy connection and ran no SSH command. With the Ctrl+C 342-384 ms after the composer's first frame, the first launch exited without a record, and the second launch made the attempt itself. Without a first launch, the measured launch made the attempt itself and also added `plugins/marketplaces/` and a temporary `claude` folder, while its rows, selections and drawn cursors were unchanged. So the fixtures' empty `proxyEvents` depend on the first launch's record, and their screens do not. Observed from the composer's first frame: the record came 0.63-0.79 s after it when quiet (`43c5b924-…`, Ctrl+C at 8.45-8.47 s), 0.62-0.72 s with the Ctrl+C at 0.95-1.44 s (`6f5815a0-…`), and 5.3-8.6 s with every logical processor busy (`43c5b924-…`, Ctrl+C at 8.5-9.0 s), in each run before its Ctrl+C. Static reading: the attempt is skipped once installed, after `policy_blocked` or 10 attempts, or before the next retry time; failure n sets the next retry 3,600,000 ms × 2^n later, at most 7 days. | Observed, not compared; the times are not bounds. The first launch under load without git, and a Ctrl+C between its last SSH command and the record, are unmeasured. SSH does not use `HTTPS_PROXY`: git runs before wave 7 had no SSH stub, and whether their ssh connected is unverified. |
| [@ list in a repository with commits, 80x24](../fixtures/discovery/mention-list-git-commits-80x24.json) | The steps of the 120x40 row give the same entries, order, selections and insertions in the window at rows 15-19, above the rule on row 20, with the composer on row 21 and the footer on row 23. The bare `@` shows `.git\`, `.gitignore`, `docs\`, `notes.txt` and `README.md`, and Down visits 13 entries. `@sec` offers nothing. Tab on `@app` gives `@src/app` and keeps the list open; Tab on the selected `src\` gives `@src\` and closes it. No request and no proxy event. | A submitted mention in git at 80x24 is unmeasured. |
| [Classic renderer panels and submissions, 80x24](../fixtures/discovery/classic-renderer-panels-80x24.json) | `/help` opens its panel below the command line on the main screen, which scrolls so that the panel ends on row 22. The General tab wraps the shortcuts into three columns, and the tab name is shown inverse. Right shows Commands: `⌕ type to search`, descriptions at column 32 cut to end at cell 77 with `…`, and `↓ 66 more`. Right again shows Custom commands with `No custom commands yet`, and Esc prints `⎿  Help dialog dismissed`. Typing `/model` lists eight matches on rows 11-21, three of them wrapped at column 32. Enter opens `Select model` with five models and the effort line, and Esc prints `⎿  Kept model as {activeModelLabel} (default)`. Submissions grow the transcript on the main screen above the composer: the prompt, `⎿  Read README.md (3 lines)`, `● ok` and the completion line. Each submission sent a naming request and its turn within milliseconds, in either order, and both naming requests carry the first prompt. After exit the main screen keeps the transcript and the resume line. | Other panels, `/tui fullscreen`, scrollback after many turns and a git workspace in the classic renderer are unmeasured. |
| Menu keys ([120x40](../fixtures/discovery/menu-keys-120x40.json), [80x24](../fixtures/discovery/menu-keys-80x24.json)) | Tab on the highlighted `/theme` inserts `/theme ` and runs nothing. Enter runs it: the theme picker opens, and Esc closes it and leaves the draft empty. Up on the first match wraps to the last, and Down on the last to the first. PageUp and PageDown move neither the selection nor the window. Esc closes the menu and keeps the draft, with no hint. A second Esc 1.4 s later draws `esc again to clear`, ending at cell 117 at 120x40 and cell 77 at 80x24, and erases it before the next reading. Backspace widens the filter, then deletes the `/` and closes the menu. A `/` typed before `hello` gives `No commands match "/hello"`. A `/` after text opens nothing, but `hello /sim` offers only the bundled `/simplify`. The 80x24 rows equal the 120x40 ones in the window at rows 15-19. Static reading: the autocomplete keybinding context binds Tab, Esc, Up and Down; Enter belongs to the prompt; PageUp and PageDown are bound only for scrolling. | Home, End, Ctrl+P, Ctrl+N and Shift+Tab are unmeasured. |
| @ list keys ([120x40](../fixtures/discovery/mention-keys-120x40.json), [80x24](../fixtures/discovery/mention-keys-80x24.json)) | `@alp` offers `alpine\`, `alpha.txt` and `alpine\one.txt`, with nothing selected. Tab and Enter both insert a folder as `@alpine\` with no space, and a file as `@alpha.txt ` with a space, and close the list. With nothing selected, Tab inserts the first suggestion and Up selects the last. Enter on a suggestion never submits. Enter with nothing selected submits the query as typed: one request with nothing attached and no naming request. Esc closes the list and keeps the draft and the cursor, with no hint. Backspace widens the query, then deletes the `@` and closes the list. An `@` typed mid-draft completes the word at the cursor and keeps the rest of the draft. | Home, End, Ctrl+P, Ctrl+N and Shift+Tab, quoted paths, and Tab when the suggestions share a prefix longer than the query outside git are unmeasured. |
| Contributed commands ([120x40](../fixtures/discovery/contributed-commands-120x40.json), [80x24](../fixtures/discovery/contributed-commands-80x24.json)) | The menu lists the built-in commands, then the user's commands and skills sorted by name with ` (user)` after the description, then the bundled skills. Clashes: a user `/simplify` replaces the bundled skill. A user `/help` is listed beside the built-in one, first and selected for `/hel`, and Enter runs the user's prompt command, not the help panel. A user command and a user skill named `probe-dup` make one entry with the skill's description, and the skill runs. Front matter: `description: [unclosed` is read as the text `[unclosed`; an unterminated `"` fails the parse, and the description is the body's first line. `commands/team/nested/leaf.md` is `/team:nested:leaf`, which `/leaf` finds. A 30-character name moves the description column from 32 to 38 at 120x40. At 80x24 the column is 36, and that name is cut from the left to `…robe-command-with-a-long-name`. Static reading: when the YAML parse fails, values holding a YAML indicator are quoted and the parse is retried; otherwise the file loads with empty front matter. | Clashes of a project command with a built-in command, of a plugin command with a user command and of an agent with a built-in agent, other YAML errors, and contributed commands below 80 columns are unmeasured. |
| Menu and @ list at narrow sizes ([70x24](../fixtures/discovery/menu-and-mention-list-70x24.json), [60x20](../fixtures/discovery/menu-and-mention-list-60x20.json), [40x20](../fixtures/discovery/menu-and-mention-list-40x20.json)) | The window keeps five rows directly above the composer's top rule: rows 15-19 at 70x24, and rows 11-15 at 60x20 and 40x20. It holds the 79 entries of 120x40 in the same order, and the 79th Down returns to the first. Descriptions start at column 32 at 70x24, 28 at 60x20 and 20 at 40x20. They wrap at a word boundary onto a second row, and one that needs more is cut to end at cell width−3 with `…`. Names too long for the name column are cut from the left: `…er-permission-prompts` (22 cells) at 60x20, and nine names to 14 cells at 40x20. There the dynamic workflow `/deep-research` is cut to 12 cells, and its `[dynamic workflow]` description starts at column 18. At every width a wrapped `[dynamic workflow]` description continues after the tag, not at the column. In the @ list the file rows keep their form. A built-in agent's description starts at column 34, 33 or 25, or three cells after ` (agent)` for a longer name, and is cut to end at cell width−3. Tab on `/he` completes `/help ` with `[command]`. Down wraps in the @ list, and Esc closes the menu or the list and keeps the draft. No request. | The header is not described; at 40 columns it shows a cut workspace path. Contributed commands below 80 columns, other widths and other heights are unmeasured. |

Evidence (wave 7):

- run-directory dependence: `17180a8e-1c4a-4563-89ec-f5dec817ec99`;
- marketplace record, the @ list in git at 80x24, and the classic renderer's panels and submissions: `43c5b924-c44d-453c-b6a5-bc19eee4b0ef`;
- the marketplace record's late and early first launches: `6f5815a0-889b-4893-b896-d60a936e710e`;
- contributed commands at 120x40: `3278d8a6-d4ff-4ca5-8a4d-d602692c543d`;
- menu keys at both sizes and @ list keys at 120x40: `58b2db97-a7b8-4563-a674-0e0b96ce9fe3`, which measured them again with End before every draft clear and agrees with their first measurement in `3278d8a6-…`;
- @ list keys and contributed commands at 80x24: `48cf3cee-9df3-475a-a62b-b6adf3b0b202`, which measured them a third time and agrees with `58b2db97-…` and `3278d8a6-…`. The 80x24 fixtures list each measured launch's writes after the Ctrl+C: `.claude.json`'s exit write, and the session transcript's last write where the launch has one;
- narrow sizes: `886615d9-242a-4738-98b3-9cc071c25ed0`.

Open: a profile signed in to an account (blocked: no authorized account). Windows Terminal itself belongs to [P50](../.scratch/full-product/issues/64-close-the-release-scope-against-evidence.md). These are comparator observations, not verification of a Ryuzi binary.

Replacement rows (same Invocation and Observation cells; only the Limit cell changes):

| [User commands](../fixtures/discovery/user-commands-120x40.json) | `<name>.md` in the profile's `commands/` is offered as `/<name>` with its `description` front-matter value, or else its first body line, followed by ` (user)`. The user group sits between the 58 built-in commands and the 21 prompt commands, sorted by name; Up on the first entry still wraps to the last. Tab completes with the argument hint one cell after the cursor. The description column is 4, plus the longest name among all commands, plus 3 (38 with a 31-cell name). Help's Custom commands tab lists them with the suffix; its Commands tab does not. No request. | Subdirectories of the profile's `commands/` and invalid front matter are in the wave 7 contributed-commands row. YAML errors other than an unclosed `[` and an unterminated `"` are unmeasured. |

| [Project commands and a name clash](../fixtures/discovery/project-commands-120x40.json) | The workspace's `.claude/commands/` entries follow the user group with ` (project)`; subdirectories join with `:` (`/frontend:forms:field`). When a project command has a user command's name, only the user copy is listed, completed, shown in help and run. Submitting `/review-pr 42` sends a session-naming request, then a turn whose user message holds `<command-message>`, `<command-name>`, `<command-args>` and the user copy's body with `$ARGUMENTS` replaced, followed by a system-role environment block. | Session-naming requests follow [ADR 0007](../docs/adr/0007-no-model-request-before-a-submitted-prompt.md). A user command's clashes with a built-in command, a bundled skill and a user skill are in the wave 7 contributed-commands row. A project command's clashes with them are unmeasured. |

| [Agents in @ mentions](../fixtures/discovery/agent-mentions-120x40.json) | Files come first, then the user, project and built-in agents together in case-insensitive order. The agent column is 6, plus the longest label, plus 3, and descriptions are cut to 60 cells with `…`. For a name in both places the project agent wins, the opposite of commands. Enter inserts `@"<name> (agent)"` and a space. A query also lists the absolute paths of the agent files the comparator loaded. A file without both `name` and `description` is offered only as a file. | Rows that show an absolute path depend on the run directory's path (wave 7 run-directory row). What is sent for an agent mention is in the wave 4 rows. |

| [Agent and MCP resource mentions on submit](../fixtures/discovery/agent-and-resource-mentions-120x40.json) | An agent mention adds no attachment row, file read or request of its own; the trailing `system`-role message starts by asking the model to invoke the agent, and the prompt is sent as typed. A resource mention inserts `@probe:probe://notes/archive` and a space; on submit the server receives one `resources/read` before the turn, the transcript shows `⎿  Read MCP resource archive from probe`, and the trailing `system`-role message starts with the resource's text. The server never receives `tools/list` or `prompts/list`. | In a run directory whose path holds `archive`, `@archive` offers the run directory first, and Down then Enter makes a folder mention (wave 7 run-directory row). User-scope, plugin or built-in agents, a binary resource, a resource template, a failing `resources/read` and two resource mentions in one prompt are unmeasured. |

| [Command menu, 80x24](../fixtures/discovery/slash-menu-80x24.json) | The menu uses rows 15-19, above the composer's top rule on row 20; the composer is on row 21 and the footer on row 23. It holds the 79 entries of 120x40 in the same order, with descriptions at column 32 in cells 32-77. A longer description wraps at a word boundary onto a second row; one longer than two rows is cut with `…`, and 33 entries take two rows. The five-row window rule holds; a two-row entry that does not fit is left out, and the window is drawn bottom-aligned. `/he` gives the ten matches of 120x40. `esc again to clear` sits on row 19, ending at cell 77. Exit 0 with the main screen empty; no request. | Built-in commands and bundled skills only. The wave 7 rows cover contributed commands at 80x24 (the column moves to 36), the menu keys and narrower sizes. The menu in a git workspace at 80x24 is unmeasured. The classic renderer at 80x24 is in the wave 6 and wave 7 rows. |

| [@ mention list, 80x24](../fixtures/discovery/mention-list-80x24.json) | Outside git, `@` lists six top-level entries, then the six built-in agents, on rows 15-19 with nothing selected; the window keeps the selection on row 17 where it can. Agent descriptions start at column 34 and are cut to end at cell 77 with `…`. `look at @sec` offers the ignored `secret.log`, since outside git the ignored file is offered. Tab replaces the query with the common prefix and keeps the list open. Nothing is written but `.claude.json`'s exit write, and no request is made. | Enter on an @ suggestion and a repository with commits at 80x24 are in the wave 7 rows. A submitted mention in git at 80x24 is unmeasured. The two tied matches follow the tied-order row. |

| [Classic renderer, 80x24](../fixtures/discovery/classic-renderer-80x24.json) | The menu replaces the footer below the composer: 11 entry rows, then an indicator row (`↑ a more`, `↓ b more`). It lists 78 entries, those of the fullscreen menu without `/scroll-speed`, with descriptions at column 32. Unselected descriptions are cut to end at cell 77 with `…`; the selected one wraps onto a second row (33 entries do). The window's top is the selected index minus 5, clamped (minus 9 at 120x40); this held at all 83 positions of each run. `/he` gives the ten matches with no indicator row, and Tab completes `/help ` with `[command]`. The @ list uses rows 8-19 with agents at column 34; Tab on `@src` completes `@src\` and keeps the list open. No request. | `/help`, `/model` and two submissions in the classic renderer at 80x24 are in the wave 7 rows. Other panels, `/tui` switching, scrollback after many turns and a git workspace are unmeasured. |
````

### Register proposal, wave 8

The text below is proposed for `plans/compatibility-register.md`, for the consolidation to apply. Its links are written relative to `plans/`. Every claim in it comes from entries 40-47 and their fixtures, or from the register rows it names.

````markdown
Proposed F03 text for `plans/compatibility-register.md` (C03 wave 8, evidence `a0920dbf-…`, `c2f96453-…`, `cc10048e-…` and `1ca81cb8-…`; full IDs in the evidence paragraph). Insert the block below after the wave 7 block's "Open: …" paragraph, and replace the four existing rows named after it.

New block, after the wave 7 "Open: …" paragraph:

**F03 entries characterized in wave 8:** P04's queue, as C03's entries 40-47:

- the menu window, the description column and long labels;
- the no-match row and filters with nothing selected, in both renderers;
- no menu after a second `/`, near misses, and repeated history lines;
- the transcript under an open list;
- argument hints, aliases and the order of tied matches;
- Tab on aliases, names in other capitals, and notices wider than the screen, in both renderers;
- argument rows after a completed name, and the hidden built-ins;
- the classic list on small screens.

Every case ran twice in conpty-capture on conhost, at the size its row names from the first launch on, under the wave 7 conditions with these differences:

- The run directories lay in a new label folder of the same probe root, checked before each batch.
- The refusing logger listened on 127.0.0.1:19150 (127.0.0.1:19151 in `c2f96453-…`). It refused each warm-up launch's `CONNECT downloads.claude.ai:443` and received no connection in the measured launches.
- git was never on `PATH`. Every launch still set `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0` and a `GIT_SSH_COMMAND` stub that logs its arguments and exits 255; no stub log was written.
- From `cc10048e-…` on, each draft clear is End, then Backspace, and the composer was checked empty after each. Those fixtures give the whole screen once and then the rows that changed.
- Bundled skills' argument hints and rows are placeholders, as their descriptions are.

| Invocation | Observation | Limit |
| --- | --- | --- |
| Menu window, column and long labels ([120x40](../fixtures/discovery/menu-window-and-long-names-120x40.json), [80x24](../fixtures/discovery/menu-window-and-long-names-80x24.json)) | The five-row window above the composer's top rule keeps up to two rows of the entries above the selected one (an entry that does not fit whole is left out), fills downward with whole entries, then fills from above while rows remain. The fixtures' `windowModel` reproduces the selection and the window at every position of the walks in all four runs of each of `a0920dbf-…` and `c2f96453-…`. Descriptions start at 4, plus the longest name, plus 3, held at two fifths of the width plus 4 when that is smaller: 38 with a 30-character user command and 52 (held) with a 50-character one at 120x40, and 36 (held) at 80x24. A label longer than the column less 6 is cut from its start: `…-command-whose-name-runs-past-the-held-column` (46 cells) at 120x40, and 30 cells at 80x24. User commands follow the built-in ones, sorted by name. No request. | User commands are the only long names measured. The fullscreen menu below 80 columns is in the wave 7 narrow-size row. |
| No-match row and filters with nothing selected ([default renderer](../fixtures/discovery/no-match-row-and-unled-filters-120x40.json), [classic](../fixtures/discovery/no-match-row-and-unled-filters-classic-120x40.json)) | Esc on the no-match row changes nothing, also a second Esc 1.5 s later; Esc Esc clears the draft and the row. On that row Down does nothing and Up recalls the newest history line. A filter that leads its first match (`/setup`, `/pl`, `/bg` …) selects it; `/hepl`, `/renderer`, `/modle` and `/stickrs` select nothing. From no selection, Up selects the last entry and Down the first, and both wrap. Tab completes the first entry with a space (`/help ` with `[command]`, `/tui ` with its two argument rows). Enter submits the draft as typed (`∷ Unknown command: /hepl. Did you mean /help?`). Both renderers agree on every selection, draft and notice; the classic list and no-match row sit below the composer's lower rule. No request. | At 120x40. Home, End, Ctrl+P, Ctrl+N and Shift+Tab on the no-match row are unmeasured. |
| [No menu, near misses and repeated history lines](../fixtures/discovery/slash-near-miss-and-history-120x40.json) | `//dep`, `/d/dep`, `/dep/x`, `/dep!`, `/x/y`, `/dé` and `/he lp` open no menu. `/dep.` draws the no-match row; `/de_p`, `/a:b`, `/-x` and `/1` list fuzzy matches unselected. Enter on `//dep` sends it as a prompt (one request). An unknown name gives `∷ Unknown command: /<name>. Did you mean /<suggestion>?`, naming a command or an alias within two edits (`/cot` gives `/cost`, `/qt` `/btw`), or the notice without a suggestion (`/zzzz-plain`). Arguments add `∷ Args from unknown skill: <arguments>`. Esc before Enter does not change the result. No request for an unknown command. `history.jsonl` skips a line equal to the session's previous one: ten actions leave six lines. | Default renderer at 120x40. History lines with pasted content are unmeasured. |
| [Transcript under an open list](../fixtures/discovery/transcript-under-open-list-120x40.json) | Each unknown command adds a notice and a blank row below the header. From the 16th, the transcript scrolls so that the newest notice stays on row 34. The five-row list and a blank row above it are drawn over the transcript, which does not move. After 20 notices, the `/` menu, the `@` list and the `/he` menu hide notices 18-20 until Esc, and the no-match row hides notice 20. No request. | Default renderer at 120x40 only. Where the list is placed against the transcript viewport was not traced. |
| Argument hints, aliases and tied matches ([hints](../fixtures/discovery/argument-hints-and-tie-order-120x40.json), [classic tie order](../fixtures/discovery/filter-tie-order-classic-120x40.json)) | `/name ` draws the command's hint one cell after the cursor. 29 of the 62 built-ins have one (`hintsByName`), an alias draws its command's, and six bundled skills draw one. `/color`, `/config`, `/effort`, `/mcp`, `/model`, `/plugin`, `/tui`, their aliases and the bundled `/claude-api` list argument rows, bottom-aligned with nothing selected. An alias, typed whole or as a prefix it leads, selects the entry that shows it, and Tab writes the alias with its command's hint: `/cos` gives `/cost `, and `/chec` gives `/checkup ` from the bundled `/doctor (checkup)`. A filter selects its first entry when it starts a name, an alias or a part after `-` (`/ag` selects `/list-agents`). For 60 filters, the default renderer's window and the classic list agree in order; the classic list lacks `/scroll-speed`. The ten longer classic lists were walked whole. Under `/to`, 15 fuzzy name matches come first, then 12 entries with a description word starting with `to`; `/diff` is the 27th and last, after `/radio`. Static reading: the sort keys are equal name, equal alias, shortest name prefix, shortest alias prefix, fuzzy score in tenths, description matches and usage; equal keys keep the matcher's input order. No request. | The matcher's input order is observed, not traced. The tie order with contributed commands is unmeasured. |
| Tab on aliases, other capitals and wide notices ([default renderer](../fixtures/discovery/alias-tab-capitals-and-wide-notices-120x40.json), [classic](../fixtures/discovery/alias-tab-capitals-and-wide-notices-classic-120x40.json)) | Both renderers give the alias selections and Tab drafts of the hints row. The filter ignores case (`/HE` and `/HELP` select `/help`), but a typed name is looked up in its own case. Esc, then Enter, gives `∷ Unknown command: /HELP` with no suggestion, and `∷ Unknown command: /Help. Did you mean /help?`. The composer wraps at cell 118, at spaces or after a `-`, else hard. Notices wrap in a 110-cell column with 2-cell indents, and a name over 200 characters is cut to 200 and `…`. The no-match row wraps hard over up to three rows. In the classic renderer, a list that reaches the screen's bottom scrolls the header away, and the next Enter or Esc draws the frame again from the top. No request; history keeps each draft whole. | At 120x40 only. Enter on `/EXIT` with the menu closed is unmeasured here. |
| [Argument rows and hidden built-ins](../fixtures/discovery/argument-rows-and-hidden-commands-120x40.json) | Tab completes the name and lists its rows unselected. Down, Down and Up move the selection, and Tab writes the value: `/tui classic`, `/mcp reconnect ` and its next row, `/plugins list` from `/plu`, `/config autoCompact=`, `/color red`, `/effort low`, `/model default`. A hidden built-in is listed only for its exact name, in any case, first and selected: `/agents` (`(removed) …`), `/heapdump`, `/pro-trial-expired`, `/workflow-launch-exec`, `/__remote-workflow` and `/sandbox`. `/upgrade`, `/extra-usage` and nine other names draw the no-match row. On Enter: `/agents` prints that its wizard was removed; `/pro-trial-expired` opens a two-option dialog that Esc closes; `/workflow-launch-exec` reports no pending handoff; `/__remote-workflow` prints `error[not-remote-session]`; and `/sandbox` says that sandboxing only works on macOS, Linux and WSL2. No request; each Enter writes a history line and a session transcript. | Enter on `/heapdump` is blocked: its dump-folder search can reach folders outside the profile and the probe root. The dialog's options, rows past the first five, and running a value that Tab wrote are unmeasured. Ryuzi follows [ADR 0038](../docs/adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md). |
| Classic list on small screens (size: [70x24](../fixtures/discovery/classic-list-size-70x24.json), [60x20](../fixtures/discovery/classic-list-size-60x20.json), [40x20](../fixtures/discovery/classic-list-size-40x20.json); padding: [70x24](../fixtures/discovery/classic-list-padding-70x24.json), [60x20](../fixtures/discovery/classic-list-padding-60x20.json), [40x20](../fixtures/discovery/classic-list-padding-40x20.json)) | The classic list takes half the screen's rows, at least 6 and at most 3 fewer than the screen: 12 rows at 70x24, and 10 at 60x20 and 40x20. A longer list draws one entry row fewer and an indicator row. The window keeps up to half its entry rows above the selection, and `windowModel` matched every position in all six runs. Unselected descriptions are cut with `…`; the selected one wraps when the list is longer or shorter than its size. At 40 columns, names are cut from the start to 14 cells. A list or no-match row opened at the screen's bottom scrolls the screen so that the frame fits, and after Esc those rows stay blank. After an Enter, the screen is drawn again from the top while everything fits. No request. | Classic renderer at these three sizes only; contributed commands below 80 columns are unmeasured. P04's classic cycle is under [P50](../.scratch/full-product/issues/64-close-the-release-scope-against-evidence.md). |

Evidence (wave 8):

- entry 40 (window, column and labels): `c2f96453-4693-4139-b164-752fab9c2dde`, which measured it again and agrees with its first measurement in `a0920dbf-753d-4c1a-88e9-9ffa6f41bf00`;
- entry 47 (classic small screens): `a0920dbf-753d-4c1a-88e9-9ffa6f41bf00`;
- entries 41-43 (no-match row and filters; no menu, near misses and history; transcript under a list): `cc10048e-9c91-40ed-97b7-9f74f472ee06`;
- entries 44-46 (hints, aliases and tie order; Tab, capitals and wide notices; argument rows and hidden built-ins): `1ca81cb8-f3e9-4886-a334-a3dd9ed7ddf8`.

Open: a profile signed in to an account (blocked: no authorized account), and Enter on `/heapdump` (blocked, as above). Windows Terminal itself belongs to [P50](../.scratch/full-product/issues/64-close-the-release-scope-against-evidence.md). These are comparator observations, not verification of a Ryuzi binary.

Replacement rows (same Invocation and Observation cells; only the Limit cell changes):

| [Command menu](../fixtures/discovery/slash-menu-120x40.json) | `/` in an empty composer opens a five-row window with the first entry selected, marked only by `❯` under `NO_COLOR`. Descriptions start at column 32 (4, plus the longest name, plus 3). 79 entries: 58 built-in commands, then 21 prompt commands, each group in ASCII order; Up and Down wrap. Esc closes the menu and keeps `/`. No history, transcript record or request. | This mode only; 80x24 is in the wave 4 rows. Colors are unverified. The window rule, the column's cap at two fifths of the width plus 4, and labels cut from their start are in the wave 8 window row. |

| [Aliases](../fixtures/discovery/aliases.json) | A match by alias shows as `/exit (quit)`, `/clear (new)` or `/clear (reset)`. The canonical command runs and is recorded in the conversation; history keeps the alias. `/clear` starts a new session with its own transcript file. | All 19 built-in aliases, and the bundled `/doctor`'s `checkup`, are shown and completed with Tab in the wave 8 hints row. Running `name`, `checkup`, `checkpoint`, `undo`, `cost` and `stats` is unmeasured. |

| [Commands with arguments](../fixtures/discovery/argument-commands.json) | Tab shows `[name]`, or every `/color` choice, as a hint. Results are `⎿` rows. `/rename <name>` persists `projects/<key>/<session>/custom-title.json` as `{customTitle, by: "user", at}`; a second rename rewrites it. No request. Bare `/rename` without a conversation and `/color mauve` are refused. | Ryuzi lists the nine `/color` choices as recorded ([ADR 0038](../docs/adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md), D35); only applying the color is session state. Every built-in's hint, and the argument rows of `/color`, `/config`, `/effort`, `/mcp`, `/model`, `/plugin` and `/tui` with Down, Up and Tab, are in the wave 8 hints and argument-rows rows. |

| [Disabled and unavailable commands](../fixtures/discovery/unavailable-commands.json) | `--disable-slash-commands` empties the command list: every `/name`, built-ins included, gets the no-match row and `∷ Unknown command: /name`. Without an account, `/usage` opens the Usage tab; typed `/upgrade` is refused with "/upgrade needs a {assistantName} subscription. This session uses ANTHROPIC_API_KEY instead."; typed `/extra-usage` gives "Unknown command". No request. | Profiles signed in to an account are unmeasured. Ryuzi keeps hidden commands hidden as the comparator does, and a hosted-service command such as `/upgrade` gives `/<name> is not available in Ryuzi.` ([ADR 0038](../docs/adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md), D35). The hidden built-ins' rows and Enter on five of them are in the wave 8 argument-rows row; Enter on `/heapdump` is blocked. |
````
- 2026-12-09, owner rulings under delegation: the owner edit of [ADR 0038](../../../docs/adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md) settles D37. `/upgrade` typed with arguments shows the comparator's own `∷ Args from /upgrade: <args>` row after `/upgrade is not available in Ryuzi.` (parity), as P04's pairs spaces120 and spaces2120 measured it. The queued Measurement item for the `Args from` row stands: which arguments get the row, such as secret-like ones and those of a command marked sensitive.
- 2026-12-09, wave 9 characterization of the wave 8 queue (on `c03/w9-c03-p04-queue`, from `b308f28`, which merged `main` at `c6633a9`): entries 48-54 ([probe conditions](#probe-conditions-for-entries-48-54)), against the pinned 2.1.337 comparator only.
  - Batches, each collected, scanned and committed before the next started:
    - `7a28825`: entry 54, evidence `9aed815f-5ed5-434b-a323-8bcdd12e8ad0`, 4 fixtures, and corrected notes in mention-keys-120x40, mention-keys-80x24, mention-list-git-commits-120x40 and mention-list-git-commits-80x24 (nothing else in those changed);
    - `5d84429`: entry 48, evidence `ac096a73-6694-4201-9f0d-61322a767875`, 2 fixtures;
    - `1715551`: entries 49 and 50, evidence `21896b3a-2dcf-431a-bb65-71238cf83f11`, 2 fixtures;
    - `9850ace`: entries 51 and 53, evidence `b185daf8-22d1-4e10-8edc-468b3fb983dd`, 3 fixtures;
    - `fa8de16`: entry 52, evidence `d2d39ff4-65c4-42a2-877a-6f87ef33b91a`, 2 fixtures.
  - Every case ran twice, each run in a fresh run directory. The fixture writers checked every listed row, drawn cursor, history line, exit status, file change, mock request and proxy event against both runs, and entry 52's `topRow` as well, and stopped at any difference. All agreed, so all seven entries are characterized. One case is blocked: the Args row of a command marked sensitive (entry 49), since the pinned build has no such command.
  - Run again on each evidence's staged, redacted captures, the writers gave byte-identical fixtures. Two writer changes during the wave were checked to leave the earlier batches' fixtures byte-identical. The first reads the draft only from the composer's row under the rule. The second uses identity placeholders in every row, an option that only the later specs turn on.
  - The comparator's hash matched before and after each run list (`batch*.log` in each evidence), and again at 09:06:20 after the last probe:
    - `9aed815f-…`: 07:49:12-07:51:12 and 07:51:46-08:01:27 (two lists);
    - `ac096a73-…`: 08:03:04-08:19:15;
    - `21896b3a-…`: 08:22:27-08:40:18;
    - `b185daf8-…`: 08:46:37-08:51:54;
    - `d2d39ff4-…`: 08:54:00-09:04:22.
  - Probe root: outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` between it and the drive root. This was checked before each batch, and by the driver before every launch. Every run used a scrubbed environment and its own profile, home, temporary and workspace directories.
  - What each run left behind is listed in each evidence's `leftovers/`: its profile and its workspace. The profile holds `.claude.json`, its backups and `settings.json`, plus `history.jsonl` and `projects/` where a launch submitted something; the session files were gone. The label folder was removed after the last batch was staged, and every process the probes started had exited.
  - Network: the refusing logger on 127.0.0.1:19120 refused one `CONNECT downloads.claude.ai:443` in each of the 26 warm-up launches and received no connection in the measured launches. No other port in 19000-19999 was bound; the mock and the watcher took ports the system chose.
  - With git on `PATH` (`foldg`, `wordg`), the warm-ups made no `CONNECT github.com:443` and ran no SSH command. Wave 7's did both, without `GIT_ALLOW_PROTOCOL=file`; that the guard prevented them here is likely but not verified. No stub log was written, so there are no SSH stub lines to report.
  - The captures were scanned for the account name, the host name, the home path and real-profile markers. Only the host name occurred. It was redacted (`REDACTIONS.md`) in 120 files of `9aed815f-…`, 71 of `ac096a73-…`, 318 of `21896b3a-…`, 72 of `b185daf8-…` and 204 of `d2d39ff4-…`.
  - A second scan found only two paths, neither of them profile content: the evidence root's own path in the driver copy (`driver/stage.py`), and the comparator's install path in each launch's `scenario.json` and `result.json`. The marker list was deleted after each scan.
  - Credential Manager held the same 41 target names before and after the runs. Only the names were compared; nothing was added or deleted.
  - Harness: wave 8's driver with new cases, plus `tools/conpty-capture` and `tools/mock-provider` of this tree, unchanged, built into the probe root. The mock answered `ok`. No pseudo-console run compared millisecond bounds, so the serial lock was not taken.
  - No Rust code or tool changed. All 365 fixtures under `fixtures/` parse as JSON.
  - The [register](../../../plans/compatibility-register.md) was not edited. The proposed F03 text is below, under "Register proposal, wave 9".
  - Still open: the unchecked Measurement item above (signed-in mode, Windows Terminal), Enter on `/heapdump`, the Args row of a command marked sensitive, and the Unverified items above.

### Register proposal, wave 9

The text below is proposed for `plans/compatibility-register.md`, for the consolidation to apply. Its links are written relative to `plans/`. Every claim in it comes from entries 48-54 and their fixtures, or from the register rows it names.

````markdown
Proposed F03 text for `plans/compatibility-register.md` (C03 wave 9, evidence `9aed815f-…`, `ac096a73-…`, `21896b3a-…`, `b185daf8-…` and `d2d39ff4-…`; full IDs in the evidence paragraph). Insert the block below after the wave 8 block's "Open: …" paragraph. Then replace the nine existing rows named after it.

New block, after the wave 8 "Open: …" paragraph:

**F03 entries characterized in wave 9:** the wave 8 queue of P04 and P03, as C03's entries 48-54:

- the open @ list's word rule;
- the `Args from` row under refusals;
- the history line of a command as typed;
- nested and indented front-matter keys;
- the scrolled transcript's top row;
- wide and emoji descriptions in the menu;
- folder suggestions inserted from the @ list.

Every case ran twice in conpty-capture on conhost, at the size its row names from the first launch on. The conditions are wave 8's, with these differences:

- The run directories lay in a new label folder of the same probe root, checked before each batch.
- The refusing logger listened on 127.0.0.1:19120. It refused the `CONNECT downloads.claude.ai:443` of each warm-up launch and received no connection in the measured launches.
- git was on `PATH` only where a row says git, in a repository with two commits.
- Every launch set `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0`, and a `GIT_SSH_COMMAND` stub that logs its arguments and exits 255. No stub log was written.
- From `21896b3a-…` on, every row uses the identity placeholders.
- The secret-like arguments were invented for the probe and appear as placeholders.

| Invocation | Observation | Limit |
| --- | --- | --- |
| Open @ list's word rule ([outside git](../fixtures/discovery/mention-word-rule-120x40.json), [git](../fixtures/discovery/mention-word-rule-git-120x40.json)) | While a file list is open, typing a second part in one write keeps the search on the token at the cursor. `@READ` after `@src\app\` or `@src` lists README.md, and Tab gives `@src\app\@README.md` or `@src@README.md`, with no space. README.md is also listed for ` READ` after `@src\app\`, `@src` or `look at @src`, and for a word after `,`, `;`, `!`, `=`, `+` or `、`. Tab then writes `README.md` in place of the word, with no `@` added. A lone `@`, a lone space, a lone `,` and `(READ` close the list; `(` is a path character, so the token becomes `@src(READ`. With no list open, a search starts only at an `@` at the start of the draft or after whitespace. So `@src\app\@READ`, `x@src`, `@src READ` and `@src,READ`, typed or pasted into an empty draft, list nothing, and neither does ` READ` after `hello`. Pasted second parts give the same results as typed ones. A second part sent as two writes 0-400 ms apart, or as one write per character, lists nothing: the first write alone closes the list. In git the same holds with `/` separators. `@./` opens the folder listing, and ` READ` closes it. No request. | At 120x40 in the default renderer. The console's read boundaries were not controlled: separate writes stand in for one write delivered in several reads. |
| [`Args from` row under refusals](../fixtures/discovery/slash-args-row-120x40.json) | The comparator's off-for-setup table holds 27 names besides `/logout`. Each, typed with an argument, gives two notices: the reason, then `∷ Args from /<name>: <args>`. The reason is the subscription notice for 19 names, the nonessential-traffic notice for 7, and the `ANTHROPIC_BASE_URL` notice for `/install-github-app`. Secret-like arguments are masked: an Anthropic key, a GitHub token and an AWS key id show as `<token>`, a Bearer value as `Bearer <token>`, and `key=<key> rest` as `key=<token> rest`. `sk-short` is shown as typed. The arguments' ends are trimmed and their inner spaces kept, and long arguments wrap in the notice column. An unknown name gives `∷ Args from unknown skill: <args>`, masked the same way. `/Upgrade x` is looked up in its own case and gets no suggestion. A hidden exact-name built-in typed with an argument runs, with no Args row. `history.jsonl` leaves out each line that holds a secret-like argument. No request. | A command marked sensitive is blocked: no command of 2.1.337 sets `isSensitive`. Static reading: its arguments become `***`, and the Args row is left out. Ryuzi's `/upgrade` follows [ADR 0038](../docs/adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md) (D37). |
| [History line as typed](../fixtures/discovery/history-line-as-typed-120x40.json) | `history.jsonl` keeps a submitted command line as typed, without its trailing spaces: `/tui  fullscreen` and `  /tui fullscreen` are kept as they are, `/login  now  ` is written as `/login  now`, and `/model  ` as `/model`. A line completed with Tab is written without the space Tab added: `/tu` Tab gives `/tui`, and `/logo` Tab gives `/logout`. A line equal to the session's previous one is skipped (`/mod` Tab after `/model  `). The transcript draws the command with single spaces and no leading ones (`❯ /tui fullscreen`). Every form of `/logout` runs. It prints `Successfully logged out from your Anthropic account.` and exits 0. It removes `customApiKeyResponses` from `.claude.json` and sets `hasCompletedOnboarding` to false. No request. | At 120x40. For lines with pasted content and `!` lines there is a static reading only: secret-like text keeps them out. Completing `/login`, and `/logout` from a signed-in profile, are unmeasured. |
| [Nested and indented front matter](../fixtures/discovery/front-matter-nesting-120x40.json) | A `description` nested under another key is not read: the command shows its body's first line, and the agent is offered only as a file. A front matter whose keys are all indented the same is read. A key indented under a top-level key with a plain value breaks the parse, and every key is lost, a top-level `description` included. The command then shows its body's first line, and an agent with a top-level `name` gets no row. A tab before a command's only key is read, because the retry turns tabs into spaces. A tab-indented `description` under a top-level `name` still fails. With both a top-level and a nested `description`, the top-level one is shown. Static reading: the YAML is parsed once, then again with values quoted and leading tabs replaced. If that also fails, the front matter is empty. No request. | At 120x40. Rows that show an absolute path depend on the run directory's path (wave 7 run-directory row). Other YAML errors are unmeasured. |
| Scrolled transcript's top row ([120x40](../fixtures/discovery/scrolled-transcript-top-row-120x40.json), [80x24](../fixtures/discovery/scrolled-transcript-top-row-80x24.json)) | The transcript uses rows 0-34 at 120x40 and rows 0-18 at 80x24. Once it scrolls, its newest row stays on the last of these rows. When the scroll offset leaves only the last row of an entry on row 0, row 0 stays blank and the entry is not drawn. This held for one-row notices, whose blank row above is off the screen, and for the last row of a 7-row Args notice. An entry with two or more rows on the screen, the header included, is drawn from its first visible row. Every other row equals the whole transcript (`topRow`). PageUp and PageDown move the transcript by half its height, rounded down (17 rows at 120x40, 9 at 80x24), and the rule holds at each offset. While the transcript is not at its bottom, `Jump to bottom (ctrl+End) ↓` is drawn over its last row, which otherwise keeps its text. No request. | Default renderer and notices only. The classic renderer, an open list, and prompts, replies and tool rows are unmeasured. The renderer code that leaves the entry out was not traced. |
| Wide and emoji descriptions ([120x40](../fixtures/discovery/menu-wide-descriptions-120x40.json), [80x24](../fixtures/discovery/menu-wide-descriptions-80x24.json)) | The menu cuts descriptions by terminal cells, not by characters. From column 32, each row holds at most 86 cells at 120x40 and 46 at 80x24. A CJK character, `👍` or `✨` takes two cells and is never split. In a two-row description, the first row breaks at the last space that fits, or, without spaces, after the last whole character. The second row ends with `…` once one more character and `…` would not fit. `x` and 100 `漢` show `x` and 42 `漢` on the first row (22 at 80x24). A short description fits on one row with ` (user)`. Down moves through two-row entries as through other entries. No request. | ZWJ sequences, flags and skin-tone modifiers are unmeasured: the inbox console host keeps only their first code point. Wide text in the @ list and in the classic renderer is unmeasured. |
| Folder suggestions from the @ list ([120x40](../fixtures/discovery/mention-folder-insert-120x40.json), [80x24](../fixtures/discovery/mention-folder-insert-80x24.json), [git 120x40](../fixtures/discovery/mention-folder-insert-git-120x40.json), [git 80x24](../fixtures/discovery/mention-folder-insert-git-80x24.json)) | A suggestion written whole, by Tab or by Enter, is followed by one space, and the list closes. This holds for folders and files alike: `@alpine\ ` (drawn cursor on column 11) and `@alpha.txt `, and in git `@src\ ` (column 8) and `@src/app\ ` (column 13). A `Z` typed next lands after the space. Tab writes a shorter text only when the suggestions share a prefix longer than the query. It then writes that prefix, with no space, and keeps the list open with its selection. `@alpine` Tab gives `@alpine\`, and outside git `@src` Tab gives `@src\` (column 7). Enter on a selected entry still writes it whole: Down Enter on `@src` gives `@src\ `. No request. | Quoted paths with spaces are unmeasured. |

Evidence (wave 9):

- entry 54 (folder suggestions): `9aed815f-5ed5-434b-a323-8bcdd12e8ad0`;
- entry 48 (word rule): `ac096a73-6694-4201-9f0d-61322a767875`;
- entries 49 and 50 (Args row, history line): `21896b3a-2dcf-431a-bb65-71238cf83f11`;
- entries 51 and 53 (front matter, wide descriptions): `b185daf8-22d1-4e10-8edc-468b3fb983dd`;
- entry 52 (top row): `d2d39ff4-65c4-42a2-877a-6f87ef33b91a`.

Open:

- a profile signed in to an account (blocked: no authorized account);
- Enter on `/heapdump` (blocked, wave 8);
- the Args row of a command marked sensitive (blocked: no such command exists in the pinned build).

Windows Terminal itself belongs to [P50](../.scratch/full-product/issues/64-close-the-release-scope-against-evidence.md). These are comparator observations, not verification of a Ryuzi binary.

Corrected rows (the Observation cell changes: a folder written whole from the @ list is followed by a space, as the wave 9 folder row records; in the first row the Limit cell changes too):

| @ list keys ([120x40](../fixtures/discovery/mention-keys-120x40.json), [80x24](../fixtures/discovery/mention-keys-80x24.json)) | `@alp` offers `alpine\`, `alpha.txt` and `alpine\one.txt`, with nothing selected. Tab and Enter both insert a folder as `@alpine\ ` and a file as `@alpha.txt `, each followed by a space, and close the list. With nothing selected, Tab inserts the first suggestion and Up selects the last. Enter on a suggestion never submits. Enter with nothing selected submits the query as typed: one request with nothing attached and no naming request. Esc closes the list and keeps the draft and the cursor, with no hint. Backspace widens the query, then deletes the `@` and closes the list. An `@` typed mid-draft completes the word at the cursor and keeps the rest of the draft. | Home, End, Ctrl+P, Ctrl+N and Shift+Tab, and quoted paths, are unmeasured. Tab when the suggestions share a prefix longer than the query is in the wave 9 folder row. |

| [@ list in a repository with commits](../fixtures/discovery/mention-list-git-commits-120x40.json) | With git on `PATH`, two commits and a clean tree, every row, selection and drawn cursor equals that of an uncommitted repository with the same files. The bare `@` lists the top level from disk, `.git\` and the ignored file included. `@sec` offers nothing. `@app` lists `src/app\`, `src/app/main.rs` and `src/app/util.rs` in git's sorted order. Tab inserts the longest common prefix `src/app` and keeps the list open. On `@src` with `src\` selected, the prefix is no longer than the query, so Tab inserts `src\` and a space and closes the list. No request. | Submodules and `respectGitignore: false` are unmeasured. |

| [@ list in a repository with commits, 80x24](../fixtures/discovery/mention-list-git-commits-80x24.json) | The steps of the 120x40 row give the same entries, order, selections and insertions in the window at rows 15-19, above the rule on row 20, with the composer on row 21 and the footer on row 23. The bare `@` shows `.git\`, `.gitignore`, `docs\`, `notes.txt` and `README.md`, and Down visits 13 entries. `@sec` offers nothing. Tab on `@app` gives `@src/app` and keeps the list open; Tab on the selected `src\` gives `@src\ `, with a space, and closes it. No request and no proxy event. | A submitted mention in git at 80x24 is unmeasured. |

Replacement rows (same Invocation and Observation cells; only the Limit cell changes):

| [User commands](../fixtures/discovery/user-commands-120x40.json) | `<name>.md` in the profile's `commands/` is offered as `/<name>` with its `description` front-matter value, or else its first body line, followed by ` (user)`. The user group sits between the 58 built-in commands and the 21 prompt commands, sorted by name; Up on the first entry still wraps to the last. Tab completes with the argument hint one cell after the cursor. The description column is 4, plus the longest name among all commands, plus 3 (38 with a 31-cell name). Help's Custom commands tab lists them with the suffix; its Commands tab does not. No request. | Subdirectories of the profile's `commands/` and invalid front matter are in the wave 7 contributed-commands row. Nested and indented keys are in the wave 9 front-matter row. YAML errors other than an unclosed `[`, an unterminated `"` and that indentation are unmeasured. |

| Contributed commands ([120x40](../fixtures/discovery/contributed-commands-120x40.json), [80x24](../fixtures/discovery/contributed-commands-80x24.json)) | The menu lists the built-in commands, then the user's commands and skills sorted by name with ` (user)` after the description, then the bundled skills. Clashes: a user `/simplify` replaces the bundled skill. A user `/help` is listed beside the built-in one, first and selected for `/hel`, and Enter runs the user's prompt command, not the help panel. A user command and a user skill named `probe-dup` make one entry with the skill's description, and the skill runs. Front matter: `description: [unclosed` is read as the text `[unclosed`; an unterminated `"` fails the parse, and the description is the body's first line. `commands/team/nested/leaf.md` is `/team:nested:leaf`, which `/leaf` finds. A 30-character name moves the description column from 32 to 38 at 120x40. At 80x24 the column is 36, and that name is cut from the left to `…robe-command-with-a-long-name`. Static reading: when the YAML parse fails, values holding a YAML indicator are quoted and the parse is retried; otherwise the file loads with empty front matter. | Clashes of a project command with a built-in command, of a plugin command with a user command and of an agent with a built-in agent, YAML errors other than these and the indentation of the wave 9 front-matter row, and contributed commands below 80 columns, are unmeasured. Wide and emoji descriptions are in the wave 9 row. |

| [Agents in @ mentions](../fixtures/discovery/agent-mentions-120x40.json) | Files come first, then the user, project and built-in agents together in case-insensitive order. The agent column is 6, plus the longest label, plus 3, and descriptions are cut to 60 cells with `…`. For a name in both places the project agent wins, the opposite of commands. Enter inserts `@"<name> (agent)"` and a space. A query also lists the absolute paths of the agent files the comparator loaded. A file without both `name` and `description` is offered only as a file. | Rows that show an absolute path depend on the run directory's path (wave 7 run-directory row). What is sent for an agent mention is in the wave 4 rows. Nested and indented keys are in the wave 9 front-matter row. |

| [No menu, near misses and repeated history lines](../fixtures/discovery/slash-near-miss-and-history-120x40.json) | `//dep`, `/d/dep`, `/dep/x`, `/dep!`, `/x/y`, `/dé` and `/he lp` open no menu. `/dep.` draws the no-match row; `/de_p`, `/a:b`, `/-x` and `/1` list fuzzy matches unselected. Enter on `//dep` sends it as a prompt (one request). An unknown name gives `∷ Unknown command: /<name>. Did you mean /<suggestion>?`, naming a command or an alias within two edits (`/cot` gives `/cost`, `/qt` `/btw`), or the notice without a suggestion (`/zzzz-plain`). Arguments add `∷ Args from unknown skill: <arguments>`. Esc before Enter does not change the result. No request for an unknown command. `history.jsonl` skips a line equal to the session's previous one: ten actions leave six lines. | Default renderer at 120x40. The history line of a command typed with spaces or completed with Tab is in the wave 9 history row. History lines with pasted content are unmeasured. |

| [Transcript under an open list](../fixtures/discovery/transcript-under-open-list-120x40.json) | Each unknown command adds a notice and a blank row below the header. From the 16th, the transcript scrolls so that the newest notice stays on row 34. The five-row list and a blank row above it are drawn over the transcript, which does not move. After 20 notices, the `/` menu, the `@` list and the `/he` menu hide notices 18-20 until Esc, and the no-match row hides notice 20. No request. | Default renderer at 120x40 only. Where the list is placed against the transcript viewport was not traced. The top row of a scrolled transcript is in the wave 9 top-row row. |

| [Disabled and unavailable commands](../fixtures/discovery/unavailable-commands.json) | `--disable-slash-commands` empties the command list: every `/name`, built-ins included, gets the no-match row and `∷ Unknown command: /name`. Without an account, `/usage` opens the Usage tab; typed `/upgrade` is refused with "/upgrade needs a {assistantName} subscription. This session uses ANTHROPIC_API_KEY instead."; typed `/extra-usage` gives "Unknown command". No request. | Profiles signed in to an account are unmeasured. Ryuzi keeps hidden commands hidden as the comparator does, and a hosted-service command such as `/upgrade` gives `/<name> is not available in Ryuzi.` ([ADR 0038](../docs/adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md), D35). Typed with arguments, `/upgrade` then shows the comparator's own `∷ Args from /upgrade: <args>` row (ADR 0038's owner edit of 2026-12-09, D37). The hidden built-ins' rows and Enter on five of them are in the wave 8 argument-rows row; Enter on `/heapdump` is blocked. The `Args from` row under the other refusals, with secret-like arguments masked, is in the wave 9 Args row. |
````
