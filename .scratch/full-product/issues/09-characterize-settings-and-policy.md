# C09: Characterize Settings and policy

ID: C09

Status: ready-for-agent

Milestone: M0

Families: F09

Seams: S1, S4

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: [D0 approval](../../../plans/README.md).

## Measurement

Give two settings sources conflicting values and one invalid value; vary workspace trust.

- [x] Capture effective value/origin and policy denial independently; a visible settings toggle is not an effective grant. The effective value is the model ID and headers the loopback mock received. The displayed value and origin come from screen captures. A denial is the `tool_result` sent back to the provider, with the workspace checked for the side effect.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

Wave 3 assignments, measured as entries 9 to 16:

- [x] Merging of keys other than `model` (`env`, `permissions.allow` and `permissions.deny`, and the nested object `hooks`) across user, project and local files, print, trusted workspace: entry 9.
- [x] Invalid project settings file, print: entry 10.
- [x] Invalid local settings file, print, including the home-directory `.config/git/ignore` write: entry 11.
- [x] Project allow against user deny for one tool, print: entry 12.
- [x] Local permission rules against user and project rules, print: entry 13.
- [x] Trust in a child folder of an accepted workspace, interactive: entry 14.
- [x] Trust in a subfolder of a git repository the run creates, and in the fresh home directory used as the workspace, interactive: entry 15.
- [x] Fix-prompt word wrap of the Settings Error dialog for paths shorter than 85 characters, longer than 136 and containing spaces, interactive: entry 16.
- [ ] Managed rules and the managed-settings notice: blocked, see [Blocked](#blocked).

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- Each run gets a new probe root in a dedicated probe directory outside the account's home directory. Before every run the runner checked that no directory between the probe root and the drive root holds `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git`. The profile directory override, home, app data, `TEMP` and the workspace lie inside the probe root, and the home directory is the workspace's parent. The environment is built from scratch: minimal `PATH` without git, `NO_COLOR=1`, telemetry, nonessential traffic and the autoupdater off. Instruction-file discovery is also disabled (`CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`), as in the first measurements.
- A dummy key is supplied, and the base URL points at [mock-provider](../../../tools/mock-provider/README.md), which replies `Mock reply.`. For the tool cases, `--queue-events` (added for this ticket) first returns one scripted Bash `tool_use` (`mkdir c09-marker`) and then the default reply.
- `HTTPS_PROXY` and `HTTP_PROXY` point at `127.0.0.1:9`, which must refuse connections. Other probes on this machine bind a responder there from time to time, so before each run or launch the runner waited until nothing had listened on the port for 5 s, then polled it about every 0.3 s until the run ended. No poll saw a listener in any run cited below; a run during which one did was discarded and repeated. No run left a process behind. In interactive runs the official marketplace auto-install is switched off, since it was the only proxied request seen in exploratory runs. The profile records this as `policy_blocked`.
- The port matters. An independent verification (evidence `5e052fad-d460-4823-a5df-bb23cd7b0228`) ran entry 4 while, by its report, another probe's responder held the port. The "continue" launch then did not exit within 20 s of the second Ctrl+C. With the port refusing, it exited 0. This is one paired comparison, so the link is observed, not proven.
- History. The first two measurements (commits 9c6e8ba and e230333) placed the probe root under the account's home directory, which the probe discipline forbids, and their raw captures held the account name. All eight entries were measured again under the conditions above and now cite that evidence. The new runs match the earlier ones except where an entry below says otherwise: entries 6 and 8 gain a profile file that the earlier runs did not leave, entry 4 corrects the path wrap, and entry 7 corrects the `/status` rows and adds a home-directory file. The earlier captures, including the verification capture `5e052fad-d460-4823-a5df-bb23cd7b0228`, now have the account name replaced with `<user>` in contents and `user` in file names. Several still hold the machine host name; see the bullet on older captures below.
- Timed rows. Some composer rows change with time: the effort notice on row 35 shows from the composer's first frame until about 10 s later, and the footer ends with ` · ← for agents` only while the draft is empty and until about 10 s after the first frame. Entries 4 to 7 state these rows from their own runs. Entries 4 to 6, and the 'local wins' case of entry 7, took a snapshot 11.5 to 13.5 s after the composer first showed to check it. In these runs the detailed transcript (Ctrl+O) also ended the effort notice early: after a second Ctrl+O, row 35 stayed blank even before 10 s.
- C03 measures these timed effects in general (evidence `09b62de4-c66a-4917-8174-ffe4f648ad99`, from its re-verification). Its rule agrees with the rows stated here and adds that a command panel also ends the effort notice early. C03's fixture is not on this branch, so the C09 fixtures cite only that evidence. Correction: the earlier version cited C03's fixture file and its superseded evidence `99b4101d-d0d5-47c5-b19c-e974e65ec5b7`.
- Interactive runs use [conpty-capture](../../../tools/conpty-capture/README.md) at 120x40. Each profile is seeded with completed onboarding and an approved key tail, so no onboarding screen or reachability check runs. Trust is seeded or left absent as each entry states.
- Settings values: user `claude-sonnet-4-6`, project `claude-opus-4-6`, local `claude-haiku-4-5`, inline `--settings` `claude-opus-4-8`. These are catalog IDs that add no warning. Without a model setting, the request carries the comparator's built-in default, `claude-opus-5-5`.
- Every case ran at least twice in separate fresh profiles. Entries 4 and 7 ran twice with each of two probe-root lengths, entry 4 again twice with each of six settings-path lengths, and the tool-running controls of entries 6 and 8 ran four times. The runs agreed after normalizing paths, UUIDs, ports, timings, clock times and the random spinner verb.
- Wave 3 (entries 9 to 16) used the conditions above, with these differences. `HTTPS_PROXY` and `HTTP_PROXY` point at `127.0.0.1:19100`, the port assigned to this runner, which nothing bound; the same 5 s quiet wait and polling applied, and no poll saw a listener in any cited run. Each case of entries 9 to 15 ran three times in fresh probe roots under the same driver: one earlier run (run 0), then runs 1 and 2. Entry 16 ran each path length twice (runs 1 and 2); only the 78- and 233-character paths and the 96-character path with spaces also ran once before (run 0). For every case, all its runs agree after the same normalizations. Trusted print cases seed only `projects[{workspaceFwd}].hasTrustDialogAccepted: true` in the profile's `.claude.json`; untrusted ones start with no `.claude.json`. The tool cases queue Bash `tool_use` turns with `--queue-events`. The comparator was the pinned build, checked by SHA-256 before the first and after the last probe.
- Wave 3, hygiene. Copies of profile files in the interactive captures of entries 14 to 16 held the machine host name; it was replaced by `<host>` before the captures were cited, and each capture's `REDACTIONS.md` lists the files. The print captures needed no redaction. No wave 3 capture holds the account name, the account's home path or real-profile content. No run created a Credential Manager entry, and no run left a process behind. The probe roots were removed after the runs; each capture keeps a copy of what its runs left.
- Older captures, hygiene, open under D9. The captures made before wave 3 that this ticket cites still hold the machine host name in copied profile files (`.claude.json` and its backups, `sessions/{pid}.json` and `sessions/{pid}.{hash}.key`), and none has a `REDACTIONS.md`. Case-insensitive occurrences: `f7ac4177-4e33-4317-a0cf-4837f9e962e4` 192, `7ff4ab91-01e6-4daf-bf74-79c27a7d43d0` 64, `5e052fad-d460-4823-a5df-bb23cd7b0228` 43 (it has only a `SCRUBBED.txt` note about the account name), `09b62de4-c66a-4917-8174-ffe4f648ad99` 78 (C03's capture), `f5ede7c0-32b8-426b-91ee-f703951bfcf0` 112, `13218946-a94a-4f69-ba23-df9de577b63c` 28, `99b4101d-d0d5-47c5-b19c-e974e65ec5b7` 26 (superseded, cited only in a correction) and `2eefe5ad-8d60-4209-b0b9-f6ed5c9b4907` 20. The first four are also cited by [invalid-project-settings-dialog](../../../fixtures/terminal/invalid-project-settings-dialog.json), which wave 3 changed. The earlier captures `9213329b-9874-4ae8-9c82-37c7f868d044`, `62dea566-546f-4b2d-83b5-62b2819b89ee`, `66a60453-a789-461c-ba69-ca181cdbe215` and `418c450c-e8ca-4f2f-b30a-a5fdc7528bf6` hold no host name. A scan found no account name or account home path in any of the twelve, and an independent verifier found no real-profile terms in the first four. Wave 3 left all of them unchanged: a node may not alter a capture it did not create, and the host-name policy and the redaction of earlier captures are the owner's decision D9.
- Wave 3, repository and home. Entry 15 creates its git repository with `git init` inside its own probe root; git is not on the comparator's `PATH`. The probe rule forbids `.git` between the probe directory and the drive root. This runner read it as allowing a repository that the run creates inside its own probe root, since nothing from the probe directory up to the drive root holds one; the check before each batch confirmed that. The home case of entry 15 uses the fresh per-run home directory itself as the workspace.

### Entries

1. **Model precedence, print.** [model-precedence-print](../../../fixtures/settings/model-precedence-print.json), evidence `9213329b-9874-4ae8-9c82-37c7f868d044`.
   - Invocation: `-p "Reply with one line."` with six combinations of user, project and local files. The workspace is untrusted.
   - Observed: for `model`, local wins over project, and project wins over user. The winning ID is sent unchanged. Stdout is `Mock reply.`, stderr is empty and the exit status is 0. The settings files are left unchanged.
   - Negative path: with no file, the built-in default is sent ([json-result](../../../fixtures/print/json-result.json)).
2. **Inline settings and source filter, print.** [setting-sources-print](../../../fixtures/settings/setting-sources-print.json), evidence `62dea566-546f-4b2d-83b5-62b2819b89ee`.
   - Observed: `--settings '{"model":…}'` wins over all three files. `--setting-sources user`, `project` and `project,local` select the expected value. `--setting-sources user` does not filter `--settings`.
   - Negative path: `--setting-sources nope` prints `Error processing --setting-sources: Invalid setting source: nope. Valid options are: user, project, local` and exits 1. Malformed inline JSON prints `Error: Invalid JSON provided to --settings` and exits 1. Neither sends a request or creates any profile entry.
3. **Invalid user settings, print.** [invalid-user-settings-print](../../../fixtures/settings/invalid-user-settings-print.json), evidence `66a60453-a789-461c-ba69-ca181cdbe215`.
   - Observed: the run proceeds and exits 0. Stderr gets a three-line notice naming the file and problem: `Invalid or malformed JSON`, or `(model): Expected string, but received number`.
   - Observed: the whole file is skipped. A valid `env` entry beside the bad `model` is not applied, and the built-in default model is sent. A valid project file still applies. The invalid file is not rewritten.
4. **Invalid project settings, interactive.** [invalid-project-settings-dialog](../../../fixtures/terminal/invalid-project-settings-dialog.json), evidence `7ff4ab91-01e6-4daf-bf74-79c27a7d43d0`.
   - Preconditions: the workspace is trusted, and the project file has a syntax error.
   - Observed: a "Settings Error" dialog on the main screen shows the path, the problem with line and column, and "Files with errors are skipped entirely". It offers Fix with Claude, Exit and fix manually, and Continue without these settings.
   - Exit, and Esc, exit 1 and leave the dialog drawn. Continue opens the composer with the default model; the project model is not applied.
   - Fix submits a bundled prompt, not recorded, that names the file. It sends a tool-less request to `claude-haiku-5-5` and the turn request to the default model.
   - The file is unchanged in every path.
   - Every launch adds a `sessions/{pid}.{hash}.key` file by the time the dialog is drawn and removes it at exit. Launches that reach the composer also add and remove `sessions/{pid}.json`. The fixture lists these for all four launches.
   - Correction: the dialog's row 4 holds the two-space indent and the first 116 characters of the path, 118 cells; the rest continues on row 5. The earlier statement said 118 characters. Runs with a 136-character path (two rows) and an 85-character path (one row, every later row one higher) both confirm it. The probe paths contain no spaces.
   - Correction: the Fix prompt's last line, `- Settings ({path}): Invalid or malformed JSON`, wraps at spaces, not by character as stated before. The prompt wraps within cells 2 to 118. A word that does not fit moves whole to the next row; only a word longer than 117 cells is cut at cell 118. So the path length decides the rows: two rows for paths of 85 and 98 characters, three rows for 110 and 114 (the `({path}):` word moves whole, and the reply moves down one row), and a cut path for 115 and 136. A sweep of these six lengths, two runs each with all four launches (evidence `f7ac4177-4e33-4317-a0cf-4837f9e962e4`), matched the rule in every run and agreed with the main evidence on everything else. Entry 16 measures shorter, longer and spaced paths and corrects where a cut word starts.
5. **Trust in two workspaces.** [trust-two-workspaces](../../../fixtures/terminal/trust-two-workspaces.json), evidence `13218946-a94a-4f69-ba23-df9de577b63c`.
   - Observed: accepting sibling A writes one `projects` entry for A. Launching in B shows the trust dialog again. Esc exits 0 with the "didn't start" message and writes nothing. A relaunch in A goes straight to the composer.
   - The profile ends with A trusted and no entry for B: there is no cross-project grant.
   - Unmeasured here: children of a trusted folder (the bundle walks ancestors), the home directory and git roots. Entries 14 and 15 measure them.
6. **Project values before trust.** [untrusted-project-values](../../../fixtures/settings/untrusted-project-values.json), evidence `2eefe5ad-8d60-4209-b0b9-f6ed5c9b4907`.
   - Print, untrusted: both requests carry the project `model` and the header set through project `env`. The project `permissions.allow` entry is ignored, with an `Ignoring 1 permissions.allow entry … has not been trusted` notice on stderr.
   - Print, untrusted: the Bash call is denied as "needs approval" and listed in `permission_denials`. No directory is created, and the exit status is 0. A trusted control runs the tool.
   - Print, directories: the untrusted run leaves the temporary entries of [json-result](../../../fixtures/print/json-result.json), including the file-watch probe. The trusted control, which runs the tool, leaves `claude/{hex16}/{sessionId}/started/` and `tasks/` instead, with no file-watch probe. In the profile it adds `session-env/`, `session-env/{sessionId}/`, `shell-snapshots/` and `shell-snapshots/login-path-{hex32}.sh`, the remembered Git Bash login PATH (see entry 8).
   - Interactive: after a second Ctrl+O the effort notice row stays blank, even before 10 s.
   - Interactive: no request is sent before the trust decision. The dialog adds "Trusting this folder loads .claude/settings.json (sets environment variables)." Declining exits 0 without a request.
   - Interactive: after accepting, the header shows the project model. The requests carry the project model and header.
7. **Effective value and origin in `/status`, `/config` and `/model`.** [model-origin-display](../../../fixtures/terminal/model-origin-display.json), evidence `f5ede7c0-32b8-426b-91ee-f703951bfcf0`.
   - Observed: every view shows the effective ID or label (local wins: `claude-haiku-4-5`). None of them shows which file supplied it.
   - `/status` lists "Setting sources: User settings, Shared project settings, Project local settings", which are the sources with files.
   - Correction: the `/status` rows (Model 16, Setting sources 17, footer 28) assume the workspace path fits on the `cwd` row, which holds 88 characters from column 30. A longer path wraps by character onto a second row and moves every later row down one; the earlier statement gave those shifted rows (17, 18, 29) without saying so.
   - Correction: with a local settings file, the launch writes `.config/git/ignore` in the home directory with the line `**/.claude/settings.local.json`. It first showed after `/status` was submitted; the trigger was not isolated. Without a local file, nothing is written there. Entries 9, 11 and 13 isolate it in print mode: a valid local file in a trusted workspace is enough.
   - Only when the project file supplies the model does a hidden startup notice (Ctrl+O) read `Using Opus 4.6 (from .claude\settings.json) · /model`.
   - Searching `/config` for `model` lists two rows: `Model` with the effective ID, and `Switch models when a message is flagged`.
   - `/model` then Esc writes no settings.
   - Static only: managed settings get "(from managed settings)", and the notice is suppressed under `--model` or `ANTHROPIC_MODEL`.
8. **User allow versus project deny, print.** [permission-allow-vs-deny-print](../../../fixtures/settings/permission-allow-vs-deny-print.json), evidence `418c450c-e8ca-4f2f-b30a-a5fdc7528bf6`.
   - Observed: with user `allow` and project `deny` for `Bash(mkdir c09-marker)` in an untrusted workspace, the second request's `tool_result` is `Permission to use Bash with command mkdir c09-marker has been denied.` with `is_error: true`.
   - The call is listed in `permission_denials` and the workspace is unchanged. Stderr is empty and the exit status is 0. With the user allow alone, the tool runs.
   - Directories: the denied run leaves the temporary entries of [json-result](../../../fixtures/print/json-result.json), including the file-watch probe. The control run adds `session-env/`, `session-env/{sessionId}/`, `shell-snapshots/` and `shell-snapshots/login-path-{hex32}.sh` to the profile and leaves `claude/{hex16}/{sessionId}/started/` and `tasks/` in the temporary directory, with no file-watch probe. The bundle removes that probe once it settles, so a process that exits earlier leaves it. The fixture compares the temporary directory without it.
   - Correction: the first version implied that the control run also kept the file-watch probe. It is absent after every control run, including those of the first measurements.
   - Correction: the login-path file holds one line, `# {epochMs} {loginPath}`. It was left after all 8 control runs of entries 6 and 8, written 96 to 129 ms before the second request. By static reading, it is written only when the home directory has no Bash startup file, `BASH_ENV` is unset and every login PATH folder is known. The earlier runs, with the probe root under the account's home directory, left `shell-snapshots/` empty. The cause was not established.
9. **Merging of other keys, print.** [settings-merge-print](../../../fixtures/settings/settings-merge-print.json), evidence `d28f5da9-6fe0-4010-991b-d77cb00cf783`.
   - Invocation: `-p "Run the merge checks." --output-format json` against seven queued Bash calls, and `-p "Reply with one line."` for the hooks case. The workspace is trusted, and user, project and local files all exist.
   - Observed, `env`: merged per variable. A variable set in several files takes the later source's value, in the order user, project, local. `printenv` returned `A-user`, `B-project`, `C-local` and `D-local`, and the header set by the user file's `ANTHROPIC_CUSTOM_HEADERS` reached all eight requests although the other files also set `env`.
   - Observed, `permissions.allow` and `permissions.deny`: unions across the files. Each file's allow rule let its own `mkdir` run, and each file's deny rule denied its own call with `Permission to use Bash with command … has been denied.` (`is_error: true`, listed in `permission_denials`). Exit 0, stderr empty, `num_turns` 8.
   - Observed, nested object `hooks`: the user and project `UserPromptSubmit` hooks both ran, and the local `Stop` hook ran too.
   - Home: the home directory gains `.config/git/ignore` holding `**/.claude/settings.local.json` (entry 11).
   - Negative path: a matching deny wins (entries 8, 12 and 13); an invalid file is skipped as a whole (entries 3, 10 and 11).
   - Choice of nested object: by static reading, the keys with their own merge rule (`fallbackModel`, `modelPicker`, `modelOverrides`, and the policy-only `modelPricing`) are replaced or restricted, so `hooks` stands for the ordinary deep merge.
   - Exploratory: `echo` of the variables was refused as "A variable in this command can't be checked before it runs" although `Bash(echo:*)` was allowed, so the probe reads them with `printenv`.
10. **Invalid project settings, print.** [invalid-project-settings-print](../../../fixtures/settings/invalid-project-settings-print.json), evidence `32a69132-240d-46d2-8cf1-cc9356ed6c23`.
   - Invocation: `-p "Reply with one line."`. The user file holds `{"model":"claude-sonnet-4-6"}`. The project file has a syntax error, or a number for `model` beside a valid `env` header. Trusted and untrusted workspaces.
   - Observed: stdout `Mock reply.`, exit 0. Stderr is entry 3's three-line notice with the project file's absolute path and `Invalid or malformed JSON` or `(model): Expected string, but received number`. Trust makes no difference.
   - Observed: the request carries `claude-sonnet-4-6`. Nothing from the invalid file applies, including the valid `env` header. The file is not rewritten. Profile and temporary entries are those of [json-result](../../../fixtures/print/json-result.json) plus `settings.json`; the untrusted run also creates `.claude.json`. The home directory is unchanged.
   - Negative path: interactively, the same file opens the Settings Error dialog (entry 4).
11. **Invalid local settings, print.** [invalid-local-settings-print](../../../fixtures/settings/invalid-local-settings-print.json), evidence `f5c6c4b0-33a8-44b2-bdb0-d0cf6a74ec57`.
   - Invocation and observations as in entry 10, with the local settings file's path in the notice. The user file still applies, and nothing from the local file does.
   - Home directory: no `.config/git/ignore` is written, trusted or untrusted. It appears only with a valid local file in a trusted workspace (entries 9 and 13).
   - Static reading: background housekeeping appends the rule when the workspace is trusted, the local source loaded and git does not report the file as tracked. Without git on `PATH` it writes `{home}\.config\git\ignore`, or `git\ignore` under `XDG_CONFIG_HOME` when that is set.
12. **Project allow versus user deny, print.** [permission-project-allow-vs-user-deny-print](../../../fixtures/settings/permission-project-allow-vs-user-deny-print.json), evidence `0c07834b-e54e-43ef-936f-75b4601d0731`.
   - Invocation: `-p "Create the marker directory." --output-format json` with the queued Bash call `mkdir c09-marker`. Project `allow` and user `deny` for `Bash(mkdir c09-marker)`, trusted and untrusted, and a trusted control with the project allow alone.
   - Observed: the user deny wins in both workspaces. The second request's `tool_result` is `Permission to use Bash with command mkdir c09-marker has been denied.` with `is_error: true`, the call is listed in `permission_denials`, the workspace is unchanged and the exit status is 0. The control runs the tool.
   - Stderr: empty when trusted. Untrusted, it holds the `Ignoring 1 permissions.allow entry from .claude/settings.json: this workspace has not been trusted. …` notice of entry 6, although the deny decides the call.
   - With entry 8, a matching deny wins in both directions between user and project settings.
13. **Local permission rules, print.** [permission-local-rules-print](../../../fixtures/settings/permission-local-rules-print.json), evidence `7138dbef-9d9b-40d9-b586-363f4cccb3e6`.
   - Invocation as in entry 12, in seven cases: local allow alone; local allow against user deny, and against project deny; user allow against local deny, and project allow against local deny, all trusted; local allow alone, and user allow against local deny, untrusted.
   - Observed: a matching deny wins between the local file and the user or project file, in both directions, with entry 12's denial. Stderr is empty and the exit status is 0 in every case.
   - Observed: a local allow rule applies in an untrusted workspace that is not a git repository, with git not on `PATH`: the tool runs and no notice is printed. A project allow rule is dropped there (entry 6).
   - Home directory: every trusted case writes `.config/git/ignore` as in entry 9; the untrusted cases write nothing there.
   - Unmeasured: a workspace inside a repository, git on `PATH` or a tracked local file. By static reading, the bundle consults git about the local file when it decides whether to drop local allow rules before trust.
14. **Trust in a child folder, interactive.** [trust-child-folder](../../../fixtures/terminal/trust-child-folder.json), evidence `9ed1c787-2660-4a41-a26d-bb4337f80bc8`.
   - Invocation: no arguments, three launches in one profile: accept the trust dialog in `ws`, then launch in `ws\child`, then again in `ws\child`. Neither folder is in a git repository.
   - Observed: accepting in `ws` writes `projects[{wsFwd}]` with `hasTrustDialogAccepted: true`. Both child launches go straight to the composer, with no dialog. Each exits 0 on Ctrl+C twice and sends no request.
   - Persisted: the child launch writes its own entry `projects[{wsFwd}/child]` with `hasTrustDialogAccepted: false` and session statistics. That entry does not block the inherited trust at the next launch.
   - Static reading: the trust check walks from the launch folder through its ancestors, to the drive root outside a repository.
   - Negative path: a sibling gets the dialog (entry 5); the folder above a trusted repository gets it (entry 15).
15. **Trust in a git subfolder and in the home directory, interactive.** [trust-git-subfolder-and-home](../../../fixtures/terminal/trust-git-subfolder-and-home.json), evidence `11a20c98-94ab-42ea-b063-6c60889c4157`.
   - Invocation: no arguments. Three sequences, each in one fresh profile: (a) accept in `outer\repo\sub`, then launch in `outer\repo`, `outer\repo\sub2` and `outer`; (b) accept in `outer`, then launch in `outer\repo\sub`; (c) accept in the home directory, then launch there again and in `home\child`.
   - Observed, repository: in a subfolder the dialog adds "This folder is part of the repository at:", the repository root with forward slashes, and "Saying yes trusts that whole repository, including anything added there later, and its settings can run commands.". The second choice reads "Yes, I trust this folder and its repository".
   - Observed, repository: accepting writes one entry, keyed by the repository root, not the launch folder. The root and the other subfolder then open the composer directly and get no entry of their own. `outer`, above the repository, shows the plain dialog; Ctrl+C twice exits 1 with the "didn't start" message.
   - Observed, above the repository: a trusted `outer` does not cover `outer\repo\sub`, which shows the repository dialog.
   - Observed, home: the dialog appends "This is your home folder, so Yes lasts for this session only." to its third paragraph, which wraps. Accepting opens the composer, whose header shows the absolute path rather than `~`. The profile gets `projects[{homeFwd}]` with `hasTrustDialogAccepted: false`. The next launch in the home directory shows the dialog again. `home\child` shows the plain dialog, without the home sentence.
   - No launch sends a request. Each run leaves the repository, its folders and the home directory's other contents unchanged.
16. **Fix-prompt word wrap, interactive.** [settings-error-fix-prompt-wrap](../../../fixtures/terminal/settings-error-fix-prompt-wrap.json), evidence `6b1efe10-16ae-41d3-a995-75936b38a6bb`.
   - Invocation: no arguments, then Enter on the Settings Error dialog (Fix with Claude), as the first launch in a fresh profile. The workspace is trusted and its project file has entry 4's syntax error. The probe root is padded so that the project settings path has 56, 60, 77, 78, 84, 137, 180, 220, 221, 231, 232 or 233 characters without spaces, or 96 or 150 characters with spaces (seven-letter words; 150 also with ten-letter words).
   - Observed, prompt: the settings line `- Settings ({path}): Invalid or malformed JSON` takes one row at 56, 60 and 77 characters, and two rows at 78 and 84, where only `JSON` or `malformed JSON` moves down. Paths of 137 and 180 characters are cut after 105 characters and take two rows; at 220 the line takes three. At 221 and 231 the cut word starts on a new row after `- Settings`, and the line takes four rows; at 232 and 233 it starts on the first row again and takes three. With spaces, the path wraps at its spaces like the rest of the line.
   - Rule: entry 4's word wrap, corrected. A word longer than 117 cells starts on the current row unless starting on a new row cuts it fewer times. For this line that happens for paths of 221 to 231 characters (by the rule also 338 to 348, unmeasured). Every run matched the corrected rule. The first version of the check, without the new-row case, failed at 221, so 231 and 232 were added to fix the boundary.
   - Observed, dialog: the path wraps at spaces within 116 cells, and a run without spaces is cut every 116 characters. So a path without spaces is cut by character as entry 4 states (233 characters take three rows), while a path with spaces breaks at a space and the space is not drawn.
   - Rows: the prompt starts on row 10 here, because the first composer of a profile shows the auto-mode notice; the settings line starts 10 rows below the prompt's first row, as in entry 4. The reply and summary follow after one blank row each.
   - Observed, files: as for entry 4's Fix launch. For workspace paths of 209 to 211 characters, the profile's per-project folder name is cut to 200 characters plus `-` and a six-character suffix; at 199 it is the full sanitized path.
   - Negative path: the other dialog choices and their exits are in entry 4.

### Blocked

- **Managed rules and the managed-settings notice.** Excluded from wave 3 by its assignment. By static reading, the comparator reads managed settings on Windows from three places: the folder `C:\Program Files\ClaudeCode` (its `managed-settings.json` and `managed-settings.d`), and the registry value `Settings` under `HKLM\SOFTWARE\Policies\ClaudeCode` and under `HKCU\SOFTWARE\Policies\ClaudeCode`, read through a native call or `reg.exe query`. The folder and the HKLM key are machine-wide, and the HKCU key is in the real account's registry hive, so none of them lies in a probe root. This build has no override for the folder: its path override returns nothing. Measuring managed permission rules, or the "(from managed settings)" origin of entry 7, would need a write to one of these places, which the probe discipline does not allow. Nothing about them is characterized; entry 7's statement stays a static reading.

### Inputs to open decisions

Recorded for the owner; nothing here decides them.

- D2 and D3, writes outside the profile and workspace: with a valid local settings file in a trusted workspace, the comparator appends `**/.claude/settings.local.json` to the global git excludes file, `{home}\.config\git\ignore` when git is absent (entries 9, 11 and 13; entry 7 saw it interactively). An invalid local file or an untrusted workspace prevents the write.
- D2, trust storage: trust for a repository subfolder is stored under the repository root (entry 15). A child folder outside a repository gets its own entry with `hasTrustDialogAccepted: false` but inherits its parent's trust (entry 14). Home-directory trust lasts one session; the profile still gets a home entry, with `hasTrustDialogAccepted: false` (entry 15).
- D4, untrusted values in print mode: an untrusted workspace's local allow rule takes effect without a notice, while its project allow rule is dropped with one (entries 6 and 13). An untrusted project allow is also dropped when a user deny decides the call, and the notice is still printed (entry 12). By static reading, a print run in the home directory never finds saved trust; it was not measured.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
