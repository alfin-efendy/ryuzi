# C09: Characterize Settings and policy

ID: C09

Status: ready-for-agent

Milestone: M0

Families: F09

Seams: S1, S4

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: 284630449fd9c4086bc951845389045381d7f1d5 for the entries below. Later entries: pending.

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Give two settings sources conflicting values and one invalid value; vary workspace trust.

- [x] Capture effective value/origin and policy denial independently; a visible settings toggle is not an effective grant. The effective value is the model ID and headers the loopback mock received. The displayed value and origin come from screen captures. A denial is the `tool_result` sent back to the provider, with the workspace checked for the side effect.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- Each run gets a new probe root in a dedicated probe directory outside the account's home directory. Before every run the runner checked that no directory between the probe root and the drive root holds `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git`. The profile directory override, home, app data, `TEMP` and the workspace lie inside the probe root, and the home directory is the workspace's parent. The environment is built from scratch: minimal `PATH` without git, `NO_COLOR=1`, telemetry, nonessential traffic and the autoupdater off. Instruction-file discovery is also disabled (`CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`), as in the first measurements.
- A dummy key is supplied, and the base URL points at [mock-provider](../../../tools/mock-provider/README.md), which replies `Mock reply.`. For the tool cases, `--queue-events` (added for this ticket) first returns one scripted Bash `tool_use` (`mkdir c09-marker`) and then the default reply.
- `HTTPS_PROXY` and `HTTP_PROXY` point at `127.0.0.1:9`, which must refuse connections. Other probes on this machine bind a responder there from time to time, so before each run or launch the runner waited until nothing had listened on the port for 5 s, then polled it about every 0.3 s until the run ended. No poll saw a listener in any run cited below; a run during which one did was discarded and repeated. No run left a process behind. In interactive runs the official marketplace auto-install is switched off, since it was the only proxied request seen in exploratory runs. The profile records this as `policy_blocked`.
- The port matters. An independent verification (evidence `5e052fad-d460-4823-a5df-bb23cd7b0228`) ran entry 4 while, by its report, another probe's responder held the port. The "continue" launch then did not exit within 20 s of the second Ctrl+C. With the port refusing, it exited 0. This is one paired comparison, so the link is observed, not proven.
- History. The first two measurements (commits 9c6e8ba and e230333) placed the probe root under the account's home directory, which the probe discipline forbids, and their raw captures held the account name. All eight entries were measured again under the conditions above and now cite that evidence. The new runs match the earlier ones except where an entry below says otherwise: entries 6 and 8 gain a profile file that the earlier runs did not leave, entry 4 corrects the path wrap, and entry 7 corrects the `/status` rows and adds a home-directory file. The earlier captures, including the verification capture `5e052fad-d460-4823-a5df-bb23cd7b0228`, now have the account name replaced with `<user>` in contents and `user` in file names.
- Timed rows. Some composer rows change with time: the effort notice on row 35 shows from the composer's first frame until about 10 s later, and the footer ends with ` · ← for agents` only while the draft is empty and until about 10 s after the first frame. Entries 4 to 7 state these rows from their own runs. Entries 4 to 6, and the 'local wins' case of entry 7, took a snapshot 11.5 to 13.5 s after the composer first showed to check it. In these runs the detailed transcript (Ctrl+O) also ended the effort notice early: after a second Ctrl+O, row 35 stayed blank even before 10 s.
- C03 measures these timed effects in general (evidence `09b62de4-c66a-4917-8174-ffe4f648ad99`, from its re-verification). Its rule agrees with the rows stated here and adds that a command panel also ends the effort notice early. C03's fixture is not on this branch, so the C09 fixtures cite only that evidence. Correction: the earlier version cited C03's fixture file and its superseded evidence `99b4101d-d0d5-47c5-b19c-e974e65ec5b7`.
- Interactive runs use [conpty-capture](../../../tools/conpty-capture/README.md) at 120x40. Each profile is seeded with completed onboarding and an approved key tail, so no onboarding screen or reachability check runs. Trust is seeded or left absent as each entry states.
- Settings values: user `claude-sonnet-4-6`, project `claude-opus-4-6`, local `claude-haiku-4-5`, inline `--settings` `claude-opus-4-8`. These are catalog IDs that add no warning. Without a model setting, the request carries the comparator's built-in default, `claude-opus-5-5`.
- Every case ran at least twice in separate fresh profiles. Entries 4 and 7 ran twice with each of two probe-root lengths, entry 4 again twice with each of six settings-path lengths, and the tool-running controls of entries 6 and 8 ran four times. The runs agreed after normalizing paths, UUIDs, ports, timings, clock times and the random spinner verb.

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
   - Correction: the Fix prompt's last line, `- Settings ({path}): Invalid or malformed JSON`, wraps at spaces, not by character as stated before. The prompt wraps within cells 2 to 118. A word that does not fit moves whole to the next row; only a word longer than 117 cells is cut at cell 118. So the path length decides the rows: two rows for paths of 85 and 98 characters, three rows for 110 and 114 (the `({path}):` word moves whole, and the reply moves down one row), and a cut path for 115 and 136. A sweep of these six lengths, two runs each with all four launches (evidence `f7ac4177-4e33-4317-a0cf-4837f9e962e4`), matched the rule in every run and agreed with the main evidence on everything else.
5. **Trust in two workspaces.** [trust-two-workspaces](../../../fixtures/terminal/trust-two-workspaces.json), evidence `13218946-a94a-4f69-ba23-df9de577b63c`.
   - Observed: accepting sibling A writes one `projects` entry for A. Launching in B shows the trust dialog again. Esc exits 0 with the "didn't start" message and writes nothing. A relaunch in A goes straight to the composer.
   - The profile ends with A trusted and no entry for B: there is no cross-project grant.
   - Unmeasured: children of a trusted folder (the bundle walks ancestors), the home directory and git roots.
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
   - Correction: with a local settings file, the launch writes `.config/git/ignore` in the home directory with the line `**/.claude/settings.local.json`. It first showed after `/status` was submitted; the trigger was not isolated. Without a local file, nothing is written there.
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

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-06, integration under owner delegation: `w2/tip` (`1a6c29d`) was merged into `main` with `--no-ff` as `284630449fd9c4086bc951845389045381d7f1d5`, without conflict. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests.
  - Integrated: the entries above, with their 5 fixtures under `fixtures/settings/` and 3 under `fixtures/terminal/`.
  - These record the comparator's behavior; they are not a Ryuzi delivery. The final verifier confirmed all 8 at `e8c9e57` (`48c03bb2-…`) but ran each print entry once rather than twice (wave 2 report, finding 5).
  - Still open: the merging, trust, rule and notice cases this ticket lists as unmeasured.
