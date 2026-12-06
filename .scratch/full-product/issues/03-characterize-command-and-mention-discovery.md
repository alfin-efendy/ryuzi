# C03: Characterize Command and mention discovery

ID: C03

Status: ready-for-agent

Milestone: M0

Families: F03

Seams: S2

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: [D0 approval](../../../plans/README.md).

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
- Each run uses a new profile directory, home, app data and `TEMP`. The environment is built from scratch:
  - minimal `PATH` without git (entry 6 adds git);
  - `NO_COLOR=1`;
  - telemetry, nonessential traffic and the autoupdater off.
- A dummy key is supplied, and the base URL points at the [loopback mock](../../../tools/mock-provider/README.md), which replies `ok` and logs every request.
- A loopback responder on the mandated proxy address answers the two startup reachability checks and refuses everything else, as in C02.
- The workspace lies outside the account's home directory, and none of its ancestors holds a `.claude` directory, `CLAUDE.md` or `CLAUDE.local.md`.
  - This departs from the plan to put the working directory under the probe directory. That directory lies under the account's home, where the comparator's ancestor walk would read the account's real `.claude` folder.
  - The profile, home and temporary directories stayed under the probe directory.
- Launch 1 of every run completes onboarding (theme, key approval, security notes) and trusts the workspace. The measured steps are relaunches into that profile and workspace.
  - During launch 1, the responder refused `downloads.claude.ai`. In entry 6, it also refused `github.com`. No measured relaunch opened a proxy connection.
- What each run left behind:
  - Profile: `.claude.json`, `settings.json`, one or two `.claude.json` backups and an empty `sessions/`, plus the following:
    - `history.jsonl`, when something was submitted or cleared;
    - `projects/<workspace key>/<session>.jsonl`, when a command or prompt left a transcript record;
    - `plugins/marketplaces/` (empty), in entry 6.
  - Home: the empty `AppData/Local` and `AppData/Roaming` that the probe script creates.
  - Temporary directory: one `claude` directory.
  - Workspace: no changes.
- Two runs of every entry were compared step by step on these values:
  - visible rows, after the listed placeholders are substituted;
  - inverse cells;
  - screen buffer and exit status;
  - file changes;
  - mock requests.

  Every entry agreed in both runs.
- Run labels:
  - Entry 1 is run-1 and run-2.
  - Entries 2 to 8 are run-4 and run-5. They used refined scenarios.
  - The exploratory run-1 of entries 2 to 8 used other step sequences and is not cited.
  - Attempts labelled run-2 and run-3 failed before the comparator started, because another probe held the proxy port. They left empty directories and no capture. The exception is entry 8's run-3, which completed and agrees with run-4 and run-5.

### Entries

1. **Command menu, 120x40.** [slash-menu-120x40](../../../fixtures/discovery/slash-menu-120x40.json), evidence `90496879-1e72-421d-bc91-cff9b7d2c634`.
   - Invocation: `/` in an empty composer.
   - Observed: a five-row window above the composer, the first entry selected and marked only by `❯` under `NO_COLOR`. Descriptions start at column 32, which is 4, plus the longest name, plus 3.
   - Observed: 79 entries. First come 58 built-in commands in ASCII order, then 21 prompt commands (bundled skills and workflows). Up and Down wrap around.
   - Observed: the window keeps the selection on its middle row. Long descriptions wrap at a word boundary, and an entry is never shown cut in part.
   - Observed: Esc closes the menu and keeps `/`. A second Esc arms "esc again to clear".
   - Observed: nothing is written to history or a transcript, and no request is made.
   - Reconciliation: 55 of the register's 94 literal names are visible and 39 are hidden in this mode. 24 visible names are not in the register.
2. **Filtering, Tab versus Enter, and help.** [filter-and-help](../../../fixtures/discovery/filter-and-help.json), evidence `4d5288bb-5fec-43cf-88d9-2d5cf7fb6a23`.
   - Invocation: `/he`, then Down ×10, Backspace ×3, then `/he` with Tab and Enter, then the Right arrow and Esc in the help panel, then `/he` with Enter.
   - Observed: ten matches in a fixed order, /help first. They use the same window and description column, and the list wraps.
   - Observed: Tab completes `/help ` and shows the argument hint `[command]`; nothing runs. Enter runs the selected command at once, whatever part of its name was typed.
   - Observed: /help opens a panel with the tabs General, Commands and Custom commands.
     - The Commands tab lists all 79 commands in one alphabetical list. Descriptions there are cut with `…` instead of wrapping.
     - Esc closes the panel and leaves the composer empty and focused.
     - Running /help writes one history line and no transcript record.
   - Negative path: deleting the whole draft closes the menu, and nothing runs.
3. **Aliases.** [aliases](../../../fixtures/discovery/aliases.json), evidence `e7f470b2-885d-4182-8d29-8778997543e4`.
   - Invocation: `/new`, `/rese` and `/clear` selected with Enter; `/reset` and `/quit` typed with the menu closed; `/qui` selected; `/exit` typed.
   - Observed: a match by alias shows as `/clear (new)`, `/clear (reset)` or `/exit (quit)`. A match by name has no annotation.
   - Observed: every path runs the canonical command. The transcript and the next request record `/clear`; history records the alias as typed or matched.
   - Observed: /clear replaces the transcript with `❯ /clear` and starts a new session. The next request carries only the new prompt.
   - Observed: /quit and /exit exit 0. After a conversation, the main screen keeps a two-line resume hint.
   - Observed: launch 2 made one session-naming request with the small model, before the second prompt's turn. Both runs did so.
   - Negative path: not exercised for aliases beyond this list.
4. **Commands with arguments.** [argument-commands](../../../fixtures/discovery/argument-commands.json), evidence `cf3365a5-c12d-47df-bc9f-13c4777f0e22`.
   - Invocation: `/ren` with Tab, then a typed name; `/rename second-name` typed in full; `/col` with Tab, then a choice selected and inserted with Tab; `/color red` typed in full.
   - Observed: Tab shows `[name]`, or every choice of `/color`, as a hint one cell after the cursor.
     - For `/color` the choices are also listed in the menu rows, without a selection. They wrap around and use the same window.
     - Tab inserts the chosen value without a trailing space.
   - Observed: results are recorded as `⎿` rows ("Session renamed to: …", "Session color reset to default", "Session color set to: red"). The session name appears at the right end of the composer's top rule.
   - Observed: the draft is empty afterwards. No request is made.
   - Negative path, without a conversation:
     - Bare `/rename` prints "Couldn't generate a name: no conversation yet. Usage: /rename <name>".
     - `/color mauve` is refused with the list of choices.
5. **Esc in a filtered menu.** [esc-in-filtered-menu](../../../fixtures/discovery/esc-in-filtered-menu.json), evidence `bca6e1f0-1027-4d14-a29d-8dc0d5bc172e`.
   - Invocation: `/he`, Left, then Esc presses spaced 1.5 s apart, or 150 ms apart (two or three presses).
   - Observed: the first Esc closes the menu only. It keeps the draft and the cursor position, even one moved with Left, and the composer keeps focus.
   - Observed: the next Esc arms "esc again to clear" for the double-press window. A third Esc within the window clears the draft and writes it to `history.jsonl`.
   - Observed: typing after the first Esc inserts at the kept cursor and reopens the menu.
   - Negative path: two quick presses leave the draft intact, with the hint showing.
6. **@ mention.** [file-mention](../../../fixtures/discovery/file-mention.json), evidence `078800e2-193b-4b5e-aa2b-b2ee90962327`.
   - Preconditions: the workspace is a git repository with nested files and one file named in `.gitignore`. Git is on `PATH`.
   - Invocation: `look at @`, Down ×9, Esc; queries `sec`, `secret.log`, `main` with Tab, `gu` with Esc, `src` with Enter on a directory, and `READ` with Enter.
   - Observed: a bare `@` lists the top level as read from disk, `.git\` and the ignored file included, then the built-in agents as `* name (agent)` rows. Nothing is selected until Down is pressed.
   - Observed: with a query, only tracked paths match, case-insensitively, with forward slashes inside. Directories end with `\`. Files are listed before agents.
   - Observed: Tab replaces the query with the only match, adds no space and leaves the list open. Enter inserts the path and one space and closes the list. A directory is not opened.
   - Observed: Esc closes the list and keeps the typed text.
   - Negative path: the ignored file is never offered for a query, not even its full name. There is no "no match" row. No request is made.
7. **Unknown command and a lone `/`.** [unknown-command](../../../fixtures/discovery/unknown-command.json), evidence `0d239007-a4c7-4da8-8571-472a6ee779bc`.
   - Invocation: `/nosuchcommand` with Enter; `/` with Esc, then Enter; `/` with Enter while the menu is open.
   - Observed: `No commands match "/nosuchcommand"` replaces the menu. Enter adds the system notice `∷ Unknown command: /nosuchcommand` and an informational transcript record. No user turn starts, and no request is made.
   - Observed: a lone `/` with the menu closed adds the user row `❯ Commands are in the form /command [args]`, and no model turn starts.
     - Contrary to the expected zero requests, this made one session-naming request to the mock in both runs.
   - Observed: Enter with the menu open runs the first entry, `/add-dir`, and opens its dialog. Esc cancels it with "Did not add a working directory."
8. **Disabled and unavailable commands.** [unavailable-commands](../../../fixtures/discovery/unavailable-commands.json), evidence `d7bf73e0-1dc9-4c9f-bea0-7ad1adc07430`.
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
- the condition that hides the effort indicator and the ` · ← for agents` footer suffix after a command runs.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
