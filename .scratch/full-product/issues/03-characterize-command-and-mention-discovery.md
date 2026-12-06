# C03: Characterize Command and mention discovery

ID: C03

Status: ready-for-agent

Milestone: M0

Families: F03

Seams: S2

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: 284630449fd9c4086bc951845389045381d7f1d5 for entries 1–8 below; b25784c69e886e37d4a3b49ce76369fe17f9032c for entries 9–16. Signed-in mode and later modes: pending.

Blocked by: none for the measured entries; [D0](../../../plans/README.md) is Approved. The remaining unchecked item is blocked by an authorized real account (signed-in mode); its Windows Terminal part moved to [P50](64-close-the-release-scope-against-evidence.md). See that item.

## Measurement

Discover a command, an alias and a workspace mention; dismiss one and invoke another.

- [x] Reconcile visible choices with descriptors by mode, capability and registry revision, including computed or contributed names. Done for one mode: interactive, fullscreen, API key profile with no account, built-in commands and bundled skills only, on Windows. See [slash-menu-120x40](../../../fixtures/discovery/slash-menu-120x40.json) `registerReconciliation`.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.
- [x] Reconcile the menu and the @ list with user, project and plugin commands, skills, agents and an MCP server, and in the classic renderer. Record what a submitted @ file mention sends, in a git repository and outside one. See entries 9-16.
- [x] Restate the session files in every launch file list as timed effects, with their timing from the composer's first frame ([ADR 0015](../../../docs/adr/0015-compare-persistent-files-not-transient-ones.md)). Define `{pid}`, `{hash}` and `{timestamp}`, and name `proxyEvents` consistently. State the key form behind the small-model requests. Measure the menu and the @ list at 80x24, and what a submitted directory, line range, path with spaces, outside file, agent or MCP resource mention sends. See entries 17-23.
- [ ] Reconcile the menu in the remaining modes: signed in to an account, and in Windows Terminal itself. Blocked:
  - Signed in to an account: no authorized account is available. The probe discipline allows no real credentials and no network beyond loopback. In the pinned build, the account profile comes from the OAuth service (`/api/oauth/profile` on `https://api.anthropic.com`, or one of three listed non-loopback hosts that `CLAUDE_CODE_CUSTOM_OAUTH_URL` accepts), not from `ANTHROPIC_BASE_URL` (static reading). The loopback mock therefore cannot supply it. Answering for that service at the loopback proxy would measure invented account replies, not the signed-in mode.
  - Windows Terminal itself: moved to [P50](64-close-the-release-scope-against-evidence.md) on 2026-12-07; until then conhost is the comparison terminal, an accepted harness limitation ([ADR 0001](../../../docs/adr/0001-parity-contract.md)). [conpty-capture](../../../tools/conpty-capture/README.md) can launch only the inbox conhost. Its README records that the conhost bundled with Windows Terminal could not be launched because access was denied. No harness drives a Windows Terminal window.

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

- `sessions/{pid}.{hash}.key` is written about 190 ms before the first frame, and `sessions/{pid}.json` about 120 ms before it. `sessions/{pid}.json` is rewritten about 25 ms after the first frame (status idle), and again when the status, the name or the session ID changes. Both are removed at exit.
- Every fixture lists these files under `timedFiles`, apart from `files`. They are observed but not compared.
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
    - Observed: Enter inserts `README.md` and a space. After submission, the transcript shows `⎿  Read README.md (3 lines)` before the reply.
    - Observed: two requests.
      - First, a session-naming request with the small model and no tools, whose `<session>` holds the prompt as typed.
      - Then the turn, which sends the file as if the model had called Read.
        - A user message with string content names the Read call with `{"file_path": "<workspace>\\README.md"}`.
        - The next user message holds the Read result, each line numbered with a tab, then in git only a git status reminder (branch `master`, seven `A  <path>` lines, no commits), then the attribution reminder, then `look at @README.md please` exactly as typed.
        - A trailing `system`-role message holds the environment block, with `Is a git repository: true` or `false`.
    - Negative path: `@probe` offers nothing outside git. No workspace path matches, and with no commands, skills or agents in the profile, no absolute configuration path is indexed (compare entry 13).
17. **Session files as timed effects.** `sessionFiles` in [slash-menu-120x40](../../../fixtures/discovery/slash-menu-120x40.json), and `timedFiles` in every fixture under `fixtures/discovery/`. Evidence `3790c10e-7fdf-4a25-aa05-f410118b389d`.
    - Preconditions: the slash-menu case at 120x40 in conhost, with the profile watcher (see the conditions for entries 17-23).
    - Invocation: two fresh relaunches, each running the steps of entry 1: `/`, Up, Down, Down ×79, Esc, Esc 600 ms later, then Ctrl+C twice.
    - Observed: the key file is written at -193 / -188 ms, through a temporary file renamed within 5 ms. It is not rewritten.
    - Observed: `sessions/{pid}.json` is created at -126 / -120 ms, without a status. It is rewritten once at +23 / +28 ms, which adds status `idle`, `updatedAt` and `statusUpdatedAt`. Nothing else rewrote it while the menu was used.
    - Observed: both files are removed at exit, about 12 ms after the second Ctrl+C and about 35 ms before the process ends. `.claude.json`'s exit write comes after the removal.
    - Observed, from the step snapshots of all 134 C03 launch captures: `sessions/{pid}.json` is also rewritten when a panel opens (status `waiting`, `waitingFor: "dialog open"`) and closes (`idle`), when a prompt or command is submitted, on `/clear` (new `sessionId`) and on `/rename` (`name`, `nameSource: "user"`).
      - A launch that starts with onboarding writes the key file before the theme picker, and `sessions/{pid}.json` only after the trust dialog.
      - In a classic relaunch, `sessions/{pid}.json` is first seen about 1 s after the first frame.
    - Fixtures: every session-file entry moved out of `files` into a sibling `timedFiles` list. Each fixture's normalizations say that these are observed but not compared.
    - Negative path: a forced kill leaves both files ([forced-kill-mid-frame](../../../fixtures/terminal/forced-kill-mid-frame.json)). This was not re-measured here.
    - Finding: ADR 0015 says `sessions/{pid}.json` is "rewritten twice in its first second". Both runs showed a creation before the first frame and one rewrite after it. `sessionFiles.adr0015Wording` records this; the ADR is unchanged.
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
    - Negative path: Backspace on a lone `/` closes the menu.
21. **@ mention list, 80x24.** [mention-list-80x24](../../../fixtures/discovery/mention-list-80x24.json), evidence `de936c4b-c09b-42b2-bf44-c881b0e3a61b`.
    - Preconditions: the workspace of entry 16, outside git, at 80x24.
    - Invocation: `@`, Down ×14, Esc, Backspace; `look at @sec`, Esc; `@src`, Down ×2, Tab, Esc; `@`, Backspace; then Ctrl+C twice.
    - Observed: `@` lists `.gitignore`, `docs\`, `notes.txt`, `README.md` and `secret.log` on rows 15-19, with nothing selected. The full list has six top-level entries, then the six built-in agents, and the 13th Down wraps. The window keeps the selection on row 17 where it can.
    - Observed: agent rows start their description at column 34, as at 120x40, and cut it to end at cell 77 with `…`.
    - Observed: `look at @sec` offers only `secret.log`, on row 19, since outside git the ignored file is offered. `@src` lists `src\`, `src\app\`, `src\lib.rs`, `src\app\util.rs` and `src\app\main.rs`.
    - Observed: Tab replaces the query with the common prefix `@src\`. The list stays open with the selection on `src\app\`.
    - Observed: nothing is written but the exit write of `.claude.json`, and no request is made.
    - Negative path: Esc closes the list and keeps the typed text. Backspace on a lone `@` closes it.
22. **Submitted @ mention breadth.** [mention-breadth-120x40](../../../fixtures/discovery/mention-breadth-120x40.json), evidence `ec4ec5b9-f6e4-4c15-8cdd-c337d6bf7e98`.
    - Preconditions: the workspace of entry 16 outside git, plus `my notes.txt` (two lines), and `outside.txt` (two lines) in the run directory. The mock records every request.
    - Invocation, one relaunch each: `look at @src`, Down, Enter, `please`, Enter; `look at @notes.txt#L2-4 please`, Enter; `look at @my`, Down, Enter, `please`, Enter; `look at @..\outside.txt please`, Enter.
    - Observed, directory: Enter inserts `@src\` and a space. The transcript shows `⎿  Listed directory src\`. The turn carries a user message naming a Bash call with `{"command": "ls '<abs>\\src'", "description": "Lists files in <abs>\\src"}`, then a user message whose reminder holds `app\nlib.rs\n` (the directory's own entries, sorted, no trailing `\`, no recursion), the attribution reminder and the prompt as typed.
    - Observed, line range: `@notes.txt#L2-4` is read with `{"file_path": <abs>, "offset": 2, "limit": 3}`, and the result holds lines 2 to 4 with their own numbers. The transcript shows `Read notes.txt (3 lines)`.
    - Observed, path with spaces: the suggestion shows `my notes.txt`, and Enter inserts `@"my notes.txt"` and a space. The Read input names the absolute path unquoted. The transcript shows `Read my notes.txt (2 lines)`.
    - Observed, outside file: `@..\outside.txt` is read with no prompt. The Read input names the file's absolute path in the run directory, and the transcript shows `Read ..\outside.txt (2 lines)`.
    - Observed: each submission sends two requests. First the session-naming request to `claude-haiku-5-5`, with no tools and the prompt in `<session>`. Then the turn to `claude-opus-5-5`, with 15 tools and a trailing `system`-role environment block (`Is a git repository: false`). After exit, the main screen keeps the two-line resume hint.
    - Negative path: none refused. Whether a path that permissions deny is refused was not exercised.
23. **Agent and MCP resource mentions on submit.** [agent-and-resource-mentions-120x40](../../../fixtures/discovery/agent-and-resource-mentions-120x40.json), evidence `35737716-8106-4184-acbb-9d6d86c96eaf`.
    - Preconditions: a workspace agent `probe-agent` and the approved stdio server `probe` with two text resources (see the conditions for entries 17-23). The mock records every request.
    - Invocation: in launch 2, `@probe-ag`, then `@"probe-agent (agent)" say hello` typed into an empty composer, then Enter. In launch 3, `@archive`, Down, Enter, `summarize it`, Enter.
    - Observed: `@probe-ag` lists the agent file by its relative path, the agent, the agent file by its absolute path, and both resources. The description column is 36, which is 6, plus the longest label that has a description (`probe:probe://notes/archive`), plus 3.
    - Observed, agent: there is no attachment row and no file read. The trailing `system`-role message starts with a sentence asking the model to invoke `probe-agent`, then the environment block. The prompt is sent as typed, and the turn goes to the main model with the usual 15 tools.
    - Observed, resource: Enter inserts `@probe:probe://notes/archive` and a space. On submit, the server receives `resources/read` with `{"uri": "probe://notes/archive"}` once, before the turn. The transcript shows `⎿  Read MCP resource archive from probe`. The trailing `system`-role message starts with the resource's text, framed as its full contents with an instruction not to read it again, then the environment block.
    - Observed: the server received `server/discover`, `initialize`, `notifications/initialized` and `resources/list` at each launch, and `resources/templates/list` at the first `@`. It never received `tools/list` or `prompts/list`.
    - Negative path: the agent mention adds no request of its own, and no request names the agent's file or body.

Unverified:

- colors;
- Windows Terminal itself, and sizes other than 120x40 and 80x24;
- at 80x24: the classic renderer, a git workspace, contributed commands that push the description column past 32, and Enter on an @ suggestion;
- in the classic renderer: help and other panels, `/tui fullscreen`, and scrollback after many turns;
- profiles signed in to an account;
- clashes of a contributed name with a built-in command or a bundled skill, between a command and a skill, and between an agent and a built-in agent;
- invalid front matter, and commands in subdirectories of the profile's `commands/`;
- running a skill, a plugin command or an MCP prompt (`prompts/get`), and what is sent for them;
- plugin hooks and MCP servers, remote marketplaces, other install scopes, and disabling or uninstalling a plugin;
- MCP tools, "Use this and all future MCP servers", user-scope and remote servers, a server that fails to start, and list-changed notifications;
- what is sent for an ignored file submitted outside git, a binary or large file, a directory with many entries, a range past the end of a file, the `#L5` form, a path that permissions deny, a user-scope, plugin or built-in agent, a binary resource, a resource template, a failing `resources/read`, and two resource mentions in one prompt;
- what the model does with an attachment, an agent mention or a resource, since the mock replies `ok`;
- when the effort notice, the footer suffix and the boot write start, to better than 0.2 s, and whether they count from the first frame or from an earlier point (the session files were timed to the millisecond in entry 17);
- session-file timing in a first launch and in the classic renderer to better than a step snapshot;
- whether panels and dialogs other than `/help` and `/usage` also end the effort notice early, and why a panel ends it.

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
    - Session files are now `timedFiles` in every fixture, with their timeline in `sessionFiles`.
    - `{pid}`, `{hash}` and `{timestamp}` are defined.
    - `user-commands-120x40.json` says `proxyEvents`.
    - Every new evidence `driver/` folder has a README that says not to rerun its scripts. The earlier `driver/` folders are left as they were.
  - ADR 0015's "rewritten twice in its first second" does not match entry 17. The ADR is left for the owner to restate.
  - The comparator's hash matched before the first probe and after the last.
  - The probe root lay outside the account's home directory, with no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` between it and the drive root.
  - The captures were scanned for the account name, the host name and real-profile markers, and only the host name occurred (in `pidDomain`). It was redacted, and each evidence `REDACTIONS.md` lists the files.
  - Credential Manager held 41 target names before and after the runs. The list of names taken before the runs was lost from the shared scratchpad, so the check after them compared the count and looked for the comparator's names. None of the names was the comparator's, and nothing was deleted.
