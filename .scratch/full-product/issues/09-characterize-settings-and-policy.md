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

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- Each run gets a new probe root. The profile directory override, home, app data, `TEMP` and the workspace lie inside it, and the home directory is the workspace's parent. The environment is built from scratch: minimal `PATH` without git, `NO_COLOR=1`, telemetry, nonessential traffic and the autoupdater off.
- A dummy key is supplied, and the base URL points at [mock-provider](../../../tools/mock-provider/README.md), which replies `Mock reply.`. For the tool cases, `--queue-events` (added for this ticket) first returns one scripted Bash `tool_use` (`mkdir c09-marker`) and then the default reply.
- `HTTPS_PROXY` and `HTTP_PROXY` point at `127.0.0.1:9`, which must refuse connections. Other probes on this machine bind a responder there from time to time, so before each run or launch the runner waited until nothing had listened on the port for 5 s, then polled it about every 0.3 s until the run ended. No poll saw a listener in any run cited below, and no run left a process behind. In interactive runs the official marketplace auto-install is switched off, since it was the only proxied request seen in exploratory runs. The profile records this as `policy_blocked`.
- The port matters. An independent verification (evidence `5e052fad-d460-4823-a5df-bb23cd7b0228`) ran entry 4 while, by its report, another probe's responder held the port. The "continue" launch then did not exit within 20 s of the second Ctrl+C. With the port refusing, it exited 0. This is one paired comparison, so the link is observed, not proven.
- All eight entries were measured again under the port condition above and now cite the new evidence. The first measurements did not check the port. After normalization, the new runs match the first ones in stdout, stderr, exit status, requests, drawn rows, modes and file effects. The only differences depend on timing: a transient `.claude.json.lock` in snapshots of entries 6 and 7, and one footer frame in entry 7. Three fixture statements were wrong or incomplete and are corrected below, in entries 4, 7 and 8. Entry 6 now states its directory effects explicitly.
- The probe root lies under the account's home directory, and the comparator walks ancestor directories for instruction files. Instruction-file discovery is therefore disabled (`CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`), and the request logs were checked to contain no ancestor rule, skill or instruction file. Exploratory interactive runs without that switch did pick up the home directory's rules; they were discarded and are not evidence.
- Interactive runs use [conpty-capture](../../../tools/conpty-capture/README.md) at 120x40. Each profile is seeded with completed onboarding and an approved key tail, so no onboarding screen or reachability check runs. Trust is seeded or left absent as each entry states.
- Settings values: user `claude-sonnet-4-6`, project `claude-opus-4-6`, local `claude-haiku-4-5`, inline `--settings` `claude-opus-4-8`. These are catalog IDs that add no warning. Without a model setting, the request carries the comparator's built-in default, `claude-opus-5-5`.
- Every case ran twice in separate fresh profiles. The runs agreed after normalizing paths, UUIDs, ports, timings, clock times and the random spinner verb.

### Entries

1. **Model precedence, print.** [model-precedence-print](../../../fixtures/settings/model-precedence-print.json), evidence `a075847c-6ed6-4c2e-88eb-12bdbac58182`.
   - Invocation: `-p "Reply with one line."` with six combinations of user, project and local files. The workspace is untrusted.
   - Observed: for `model`, local wins over project, and project wins over user. The winning ID is sent unchanged. Stdout is `Mock reply.`, stderr is empty and the exit status is 0. The settings files are left unchanged.
   - Negative path: with no file, the built-in default is sent ([json-result](../../../fixtures/print/json-result.json)).
2. **Inline settings and source filter, print.** [setting-sources-print](../../../fixtures/settings/setting-sources-print.json), evidence `82637fec-a8f5-401b-82e3-980bab014cbd`.
   - Observed: `--settings '{"model":…}'` wins over all three files. `--setting-sources user`, `project` and `project,local` select the expected value. `--setting-sources user` does not filter `--settings`.
   - Negative path: `--setting-sources nope` prints `Error processing --setting-sources: Invalid setting source: nope. Valid options are: user, project, local` and exits 1. Malformed inline JSON prints `Error: Invalid JSON provided to --settings` and exits 1. Neither sends a request or creates any profile entry.
3. **Invalid user settings, print.** [invalid-user-settings-print](../../../fixtures/settings/invalid-user-settings-print.json), evidence `242c7c54-1c13-465e-963e-a78b6c11149a`.
   - Observed: the run proceeds and exits 0. Stderr gets a three-line notice naming the file and problem: `Invalid or malformed JSON`, or `(model): Expected string, but received number`.
   - Observed: the whole file is skipped. A valid `env` entry beside the bad `model` is not applied, and the built-in default model is sent. A valid project file still applies. The invalid file is not rewritten.
4. **Invalid project settings, interactive.** [invalid-project-settings-dialog](../../../fixtures/terminal/invalid-project-settings-dialog.json), evidence `479badb6-8ebf-4b1a-a167-cef56bc865e5`.
   - Preconditions: the workspace is trusted, and the project file has a syntax error.
   - Observed: a "Settings Error" dialog on the main screen shows the path, the problem with line and column, and "Files with errors are skipped entirely". It offers Fix with Claude, Exit and fix manually, and Continue without these settings.
   - Exit, and Esc, exit 1 and leave the dialog drawn. Continue opens the composer with the default model; the project model is not applied.
   - Fix submits a bundled prompt, not recorded, that names the file. It sends a tool-less request to `claude-haiku-5-5` and the turn request to the default model.
   - The file is unchanged in every path.
   - Every launch adds a `sessions/{pid}.{hash}.key` file by the time the dialog is drawn and removes it at exit. Launches that reach the composer also add and remove `sessions/{pid}.json`. The fixture now lists these for all four launches.
5. **Trust in two workspaces.** [trust-two-workspaces](../../../fixtures/terminal/trust-two-workspaces.json), evidence `4b748f00-3e5d-4aae-b427-857c406e835b`.
   - Observed: accepting sibling A writes one `projects` entry for A. Launching in B shows the trust dialog again. Esc exits 0 with the "didn't start" message and writes nothing. A relaunch in A goes straight to the composer.
   - The profile ends with A trusted and no entry for B: there is no cross-project grant.
   - Unmeasured: children of a trusted folder (the bundle walks ancestors), the home directory and git roots.
6. **Project values before trust.** [untrusted-project-values](../../../fixtures/settings/untrusted-project-values.json), evidence `30b2a291-f1aa-4d22-b010-6778c0f0028c`.
   - Print, untrusted: both requests carry the project `model` and the header set through project `env`. The project `permissions.allow` entry is ignored, with an `Ignoring 1 permissions.allow entry … has not been trusted` notice on stderr.
   - Print, untrusted: the Bash call is denied as "needs approval" and listed in `permission_denials`. No directory is created, and the exit status is 0. A trusted control runs the tool.
   - Print, directories: the untrusted run leaves the temporary entries of [json-result](../../../fixtures/print/json-result.json), including the file-watch probe. The trusted control, which runs the tool, leaves `claude/{hex16}/{sessionId}/started/` and `tasks/` instead, with no file-watch probe.
   - Interactive: no request is sent before the trust decision. The dialog adds "Trusting this folder loads .claude/settings.json (sets environment variables)." Declining exits 0 without a request.
   - Interactive: after accepting, the header shows the project model. The requests carry the project model and header.
7. **Effective value and origin in `/status`, `/config` and `/model`.** [model-origin-display](../../../fixtures/terminal/model-origin-display.json), evidence `b67846b3-b7d5-4b14-af87-5eb02e1c8768`.
   - Observed: every view shows the effective ID or label (local wins: `claude-haiku-4-5`). None of them shows which file supplied it.
   - `/status` lists "Setting sources: User settings, Shared project settings, Project local settings", which are the sources with files.
   - Only when the project file supplies the model does a hidden startup notice (Ctrl+O) read `Using Opus 4.6 (from .claude\settings.json) · /model`.
   - Searching `/config` for `model` lists two rows: `Model` with the effective ID, and `Switch models when a message is flagged`.
   - `/model` then Esc writes no settings.
   - Static only: managed settings get "(from managed settings)", and the notice is suppressed under `--model` or `ANTHROPIC_MODEL`.
8. **User allow versus project deny, print.** [permission-allow-vs-deny-print](../../../fixtures/settings/permission-allow-vs-deny-print.json), evidence `f70441a2-bf7a-4cd1-aabd-6ca29db93446`.
   - Observed: with user `allow` and project `deny` for `Bash(mkdir c09-marker)` in an untrusted workspace, the second request's `tool_result` is `Permission to use Bash with command mkdir c09-marker has been denied.` with `is_error: true`.
   - The call is listed in `permission_denials` and the workspace is unchanged. Stderr is empty and the exit status is 0. With the user allow alone, the tool runs.
   - Directories: the denied run leaves the temporary entries of [json-result](../../../fixtures/print/json-result.json), including the file-watch probe. The control run adds `session-env/` and `shell-snapshots/` to the profile and leaves `claude/{hex16}/{sessionId}/started/` and `tasks/` in the temporary directory, with no file-watch probe. The bundle removes that probe once it settles, so a process that exits earlier leaves it. The fixture compares the temporary directory without it.
   - Correction: the first version implied that the control run also kept the file-watch probe. It is absent after every control run, including those of the first measurements.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
