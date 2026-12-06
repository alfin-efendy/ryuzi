# C03: Characterize Command and mention discovery

ID: C03

Status: ready-for-agent

Milestone: M0

Families: F03

Seams: S2

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: 284630449fd9c4086bc951845389045381d7f1d5 for the entries below. Later modes: pending.

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Discover a command, an alias and a workspace mention; dismiss one and invoke another.

- [x] Reconcile visible choices with descriptors by mode, capability and registry revision, including computed or contributed names. Done for one mode: interactive, fullscreen, API key profile with no account, built-in commands and bundled skills only, on Windows. See [slash-menu-120x40](../../../fixtures/discovery/slash-menu-120x40.json) `registerReconciliation`.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.
- [ ] Reconcile the menu in the other modes: signed in to an account, with user, project or plugin commands, skills, agents or MCP servers, in the classic renderer, and in Windows Terminal itself.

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

Fixtures therefore list row 35 only when a menu row or a notice holds it, and they show the footer without the suffix. File lists leave out the boot write, backups, and the lock and temporary files of a `.claude.json` write.

### Fixture text

- Built-in commands and the four built-in prompt commands in the register (`/init`, `/insights`, `/statusline`, `/team-onboarding`) are recorded as shown, with the ADR 0001 identity substitution.
- The descriptions of bundled skills and workflows and of built-in agents are not copied. They appear as `{bundledSkillDescription '/name'}` and `{agentRow 'name'}`, and the raw text stays in the evidence.
- If Ryuzi is to show its own text in those rows, that text is a product decision, not a measurement.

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

Unverified:

- colors;
- Windows Terminal itself, other sizes and the classic renderer;
- profiles signed in to an account;
- user, project and plugin commands, agents and MCP servers;
- what is sent when a mention or argument is submitted;
- mention search in a workspace that is not a git repository;
- when the timed effects start, to better than 0.2 s, and whether they count from the first frame or from an earlier point;
- whether panels and dialogs other than `/help` and `/usage` also end the effort notice early, and why a panel ends it.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-06, integration under owner delegation: `w2/tip` (`1a6c29d`) was merged into `main` with `--no-ff` as `284630449fd9c4086bc951845389045381d7f1d5`, without conflict. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests.
  - Integrated: the entries above, with their 8 fixtures under `fixtures/discovery/` and the timed effects `09b62de4-…`.
  - These record the comparator's behavior; they are not a Ryuzi delivery. The final verifier re-measured only the slash menu (`5ae624ba-…`); the other seven fixtures rest on the round-2 check at `e9fdd98`, whose files are identical (wave 2 report, finding 5).
  - Still open: the unchecked Measurement item above.
