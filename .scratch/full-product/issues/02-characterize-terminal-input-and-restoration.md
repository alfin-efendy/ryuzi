# C02: Characterize Terminal input and restoration

ID: C02

Status: ready-for-agent

Milestone: M0

Families: F02

Seams: S2

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: [D0 approval](../../../plans/README.md).

## Measurement

Launch, paste a multiline draft, resize a focused selector, cancel, exit; repeat in each advertised view.

- [x] Record size, keys, focus, cells, cursor and restored terminal, not just a screenshot after exit. [conpty-capture](../../../tools/conpty-capture/README.md) records the cell grid, cursor, modes, raw output, exit status and directory changes after every step.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.
- [ ] Repeat composer editing at 80x24 (one complete run only), repeat composer editing in the classic renderer, and repeat the cases in Windows Terminal itself.

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- The host is conpty-capture on the inbox Windows pseudo console (conhost) with `WT_SESSION` set. It is not Windows Terminal. REA process capture reports `capability_unavailable` on Windows.
- The profile directory, home, app data, `TEMP` and the workspace are new for each run. The environment is built from scratch: minimal `PATH` without git, `NO_COLOR=1`, telemetry, nonessential traffic and the autoupdater off.
- A dummy key is supplied, and the base URL points at a loopback mock that replies `ok`.
- The startup reachability check needs `api.anthropic.com` and `platform.claude.com`. A loopback responder on the mandated proxy address answers those two checks with HTTP 200 under a probe CA, and refuses everything else.
- Terminal queries go unanswered. Keys are sent as win32-input-mode records. Pastes are bracketed and use CR line breaks.
- The probe workspaces lie under the account's home directory. The comparator walks ancestor directories, so it loaded that home's `.claude` rules and skills into its prompt and its command menu. The fixtures exclude everything this affected. The mock logs were reduced to metadata and typed text. Probing stopped when this was found.

### Entries

1. **Capture harness.** `tools/conpty-capture` runs any executable unchanged from a scenario file. A scenario sets a fixed ConPTY size, a scrubbed environment, keys, text, bracketed paste, resize, waits and termination. ConPTY via `windows-sys` is used because REA has no Windows PTY capture.
2. **First run, 120x40.** [first-run-120x40](../../../fixtures/terminal/first-run-120x40.json), evidence `cea89245-6b08-40d7-a03d-bd02d3d9d32f`.
   - Invocation: `claude` with no arguments, interactive, default fullscreen renderer.
   - Preconditions: fresh profile, untrusted workspace.
   - Observed: theme picker ("Let's get started.", 7 options), then the API key dialog with "No (recommended)" focused, then the security notes.
   - Observed: the trust dialog then replaces the onboarding in place, with "No, exit" first and focused. Accepting enters the alternate screen with mouse reporting.
   - Observed: profile writes after each step (settings theme, approved key tail, onboarding flags, workspace trust).
   - Negative path: with no reachable proxy, the app prints "Unable to connect to Anthropic services" and exits 1 before the theme picker.
3. **First run, 80x24.** [first-run-80x24](../../../fixtures/terminal/first-run-80x24.json), evidence `112579fa-3c96-4641-a575-b44aa9883566`.
   - Observed: there is no welcome art. The workspace path breaks by character at the edge. The header path is cut with `…` to 76 cells.
   - Observed: neither trust choice label is truncated. The expected truncated label was not observed.
4. **Trust decline, 120x40.** [trust-decline](../../../fixtures/terminal/trust-decline.json), evidence `9052009e-6ed3-4079-800e-5413ca09188f`.
   - Preconditions: launched after 45 shell lines.
   - Enter on "No, exit" exits 1, Esc exits 0, and Ctrl+C twice exits 1. All three print "… didn't start because this folder isn't trusted." under the dialog, which stays on the main screen.
   - The shell scrollback is intact and the modes are reset, except focus reporting.
   - Nothing about trust is persisted. A relaunch goes straight to the trust dialog.
5. **Relaunch in the accepted workspace.** [relaunch-trusted-workspace](../../../fixtures/terminal/relaunch-trusted-workspace.json), evidence `cea89245-6b08-40d7-a03d-bd02d3d9d32f` (second launch).
   - The composer frame appears first, with no first-run screens and no auto-mode notice.
   - The footer and effort rows, the drawn inverse cursor and the modes are recorded.
   - `/exit` exits 0 and leaves the main screen empty.
6. **Composer editing, 120x40.** [composer-editing-120x40](../../../fixtures/terminal/composer-editing-120x40.json), evidence `789703f0-934b-460d-997e-b837c3e5326d`.
   - Ctrl+J and backslash+Enter insert newlines. Wide characters take two cells.
   - A 3-line paste is inserted inline. A paste with more than two line breaks becomes `[Pasted text #1 +4 lines]` and is expanded on submit.
   - Shift+Enter sent as a win32-input record submits the draft. The kitty sequence `CSI 13;2u` inserts a newline.
   - Ctrl+C clears the draft and arms exit.
   - **80x24: blocked.** It has only one complete run. The second run was stopped when the ancestor `.claude` loading was found.
7. **Resize with a draft.** [resize-with-draft](../../../fixtures/terminal/resize-with-draft.json), evidence `b1d0d36b-6f3b-458b-8fc4-30b10d835fec`.
   - Going from 120x40 to 80x24 and back rewraps the draft and keeps the drawn cursor at the draft's end.
   - After exit, all 45 shell lines are present exactly once.
   - Windows Terminal's own reflow is unverified: the harness does not reflow.
8. **Exit paths and renderer toggle.** [exit-paths](../../../fixtures/terminal/exit-paths.json), evidence `ec0d9bd5-a089-4267-92fd-a5703eb2eba1`.
   - Ctrl+C or Ctrl+D twice exits 0. The Ctrl+C hint expires within 4 seconds. With a draft, Ctrl+D deletes forward. `/exit` exits 0.
   - A forced termination exits 1 and leaves the alternate screen, mouse, paste and keyboard modes set. The next launch falls back to the classic renderer with a notice.
   - `/tui classic` and `/tui fullscreen` work offline.
     - Classic draws inline on the main screen and writes `"tui": "default"`.
     - Fullscreen uses the alternate screen and leaves the last classic frame on the main screen.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
