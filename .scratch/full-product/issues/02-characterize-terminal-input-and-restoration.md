# C02: Characterize Terminal input and restoration

ID: C02

Status: ready-for-agent

Milestone: M0

Families: F02

Seams: S2

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: 284630449fd9c4086bc951845389045381d7f1d5 for entries 1–9 below; 1da560443a65f9314f830311e3b6b18018e1702f for entries 10 and 11 and the wave 3 re-measurement of entries 2, 3 and 7. Later entries: pending.

Blocked by: none. [D0](../../../plans/README.md) is approved.

## Measurement

Launch, paste a multiline draft, resize a focused selector, cancel, exit; repeat in each advertised view.

- [x] Record size, keys, focus, cells, cursor and restored terminal, not just a screenshot after exit. [conpty-capture](../../../tools/conpty-capture/README.md) records the cell grid, cursor, modes, raw output, exit status and directory changes after every step.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.
- [x] Repeat composer editing at 80x24 (entry 6).
- [x] Restate the time-dependent rows (effort notice, agents suffix, editor and paste hints, Ctrl+C hint) as `timedEffects` with measured onset and expiry (entries 3, 5, 6 and 8).
- [x] Time a forced termination against the output of a frame (entry 9).
- [x] Repeat composer editing in the classic renderer at 120x40 and 80x24 (entry 10).
- [x] Measure the second forced-kill strike (entry 11).
- [x] Re-measure the first run at both sizes and resize with a draft under the clean probe root (entries 2, 3 and 7).
- [ ] Repeat the cases in Windows Terminal itself: moved to [P50](64-close-the-release-scope-against-evidence.md) on 2026-12-07. Until then conhost is the comparison terminal, an accepted harness limitation ([ADR 0001](../../../docs/adr/0001-parity-contract.md)), because the console host bundled with Windows Terminal could not be launched from the harness (access denied; see the Limits in the [conpty-capture README](../../../tools/conpty-capture/README.md)).

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- The comparator is the pinned build. Its hash was checked before the first probe and after the last.
- The host is conpty-capture on the inbox Windows pseudo console (conhost) with `WT_SESSION` set. It is not Windows Terminal. REA process capture reports `capability_unavailable` on Windows.
- The profile directory, home (`HOME` and `USERPROFILE`), app data, `TEMP`, `TMP` and the workspace are new for each run. The environment is built from scratch:
  - minimal `PATH` without git;
  - `NO_COLOR=1`;
  - telemetry, nonessential traffic and the autoupdater off;
  - no inherited provider or session variables.
- A dummy key is supplied, and the base URL points at a loopback mock that replies `ok` and logs every request.
- The startup reachability check needs `api.anthropic.com` and `platform.claude.com`. A loopback responder on the mandated proxy address answers those two checks with HTTP 200 under a probe CA, and refuses everything else.
- Terminal queries go unanswered. Keys are sent as win32-input-mode records. Pastes are bracketed and use CR line breaks.
- The workspace lies outside the account's home directory, and none of its ancestors holds a `.claude` directory, `CLAUDE.md` or `CLAUDE.local.md`. The comparator therefore loads only its built-in commands and no project instructions.
- Wave 2 (entries 4, 6, 9 and the `timedEffects` of entries 3, 5 and 8) put every directory of a run, the profile and home included, under one probe root on another drive than the account's home. That root and the drive root hold no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git`; this was checked before each batch. The wave 2 fix-up (composer steps at two pacings, entry 6; the mode-rewrite threshold, entry 8) used the same conditions. A second fix-up ran no comparator probe: it re-read the existing captures for the editor hint's onset, the synchronized-update chunks and the prompt cells of entries 5, 8 and 9.
- Wave 3 (entries 10 and 11, and the re-measurement of entries 2, 3 and 7) used the same conditions under a new label directory of that probe root. The root and the drive root were checked for those files before each batch, and the probe script checked them again before each run. Each launch started its own loopback mock, and the responder ran on the mandated proxy address for the length of each run, except in the negative path of entry 2, where nothing listened there.
- The wave 3 fix-up re-measured entry 11 in three more runs under the same conditions, under its own label directory of that probe root, with its own probe CA. The root and the drive root were checked for those files before the batch, and the probe script checked them before each run.
- A second wave 3 fix-up ran no comparator probe. It re-read the captures `cad40f79`, `cecf5972` and `2217b26e` and moved the start-up times of entry 10's first step and entry 2's negative path out of the expectations into `observed` fields, which are not compared.
- What each wave 2 run left behind:
  - Profile: `.claude.json`, `settings.json`, one `.claude.json` backup and an empty `sessions/`, plus `history.jsonl`, `projects/<workspace key>/<session>.jsonl` and an empty `projects/<workspace key>/memory/` where a prompt was submitted (entries 6 and 9).
  - Home: the empty `AppData/Local` and `AppData/Roaming` that the probe script creates.
  - Temporary directory: one empty `claude` directory.
  - Workspace: no changes.
  - During onboarding the responder refused `downloads.claude.ai`. No relaunch opened a proxy connection.
  - Wave 3 runs left the same, plus `history.jsonl` and a session transcript where `/tui classic` or `/tui fullscreen` was submitted. The offline first runs (entry 2's negative path) left only `.claude.json`, one backup and an empty `sessions/`. Credential Manager held the same target names (names compared, never values) before the first wave 3 probe and after the last, and again before and after the fix-up runs, so no entry was created or deleted.
- Supersession. The first measurements of entries 4 and 6 ran in workspaces under the account's home directory. Because the comparator walks ancestor directories, it loaded that home's `.claude` rules into its prompt and its skills into the command menu. Wave 2 re-measured both, and the paste length limit, under the conditions above. The new runs agree with every expectation the old ones backed. The fixtures, this ticket and the register cite only the new evidence. The superseded raw captures are no longer cited and are left as they are; their redaction is the owner's decision (D9).
- Entries 5 and 8 otherwise rest on the earlier measurements, whose workspaces lay outside the account's home directory. Those runs checked the ancestors for `.claude`, `CLAUDE.md` and `CLAUDE.local.md` only, not for `AGENTS.md` or `.git`. In the first measurements the home's skills had moved the menu's description column from 32 to 35, so the first versions of fixtures 5 and 8 were wrong; they were corrected before wave 2.
- Wave 3 re-measured entries 2, 3 and 7, whose first measurements had the same gap, under the conditions above. The new runs agree with every expectation of the earlier ones, and the timed rows fall within their tolerances. The fixtures cite the new evidence and keep the earlier evidence as `earlierEvidence`.
- Two runs of every entry were compared step by step after the listed normalizations: visible rows, inverse cells, buffer, modes, title, process state, file changes, mock requests and proxy requests. Composer editing had four runs per size, two at each of two input pacings. Snapshots that fell inside the interval in which a timed row expired are the only differences; each fixture names them. A step value that depends on elapsed time is written as a `timed` rule with what the runs `observed`, and is compared by the rule.
- Redaction. Copies of profile files in this ticket's captures held the machine host name (`fullscreenBootPending` in `.claude.json`, `pidDomain` in `sessions/`). It was replaced by `<host>` in every evidence directory this ticket cites: the wave 2 directories, and the wave 1 directories of entries 2, 3, 5, 7 and 8 (`15cfed00`, `8fba28b9`, `b64397ec`, `b9993f29`; 12, 6, 54 and 24 files). Each directory's `redactions.json` records the change. Only those profile-file copies changed; `raw.vt`, `chunks.jsonl`, the step records and every other file held no occurrence and are unchanged. No cited directory holds the account name, the account's home path or real-profile content. The captures named in finding 4 of the wave 1 report and other tickets' captures are left to the owner's redaction decision (D9).
- Wave 3 redaction. The six wave 3 directories (`cad40f79`, `cecf5972`, `dbb182ec`, `2217b26e`, `d4582160`, `d952aba5`) were scanned before copying for the account name, the host name, the account's home path and real-profile content. Only the host name occurred, in the same profile-file copies and in the strike analysis files. It was replaced by `<host>` in 76, 77, 90, 6, 6 and 24 files; each directory's `REDACTIONS.md` and `redactions.json` record the change. A second scan of the copies found no occurrence. No earlier directory was touched.
- Wave 3 fix-up redaction. The new directory `4b60df24` was scanned the same way before copying. Only the host name occurred, in the same profile-file copies and the normalized observations; it was replaced by `<host>` in 90 files, recorded in its `REDACTIONS.md` and `redactions.json`. A second scan found no occurrence. No earlier directory was touched.

### Entries

1. **Capture harness.** `tools/conpty-capture` runs any executable unchanged from a scenario file. A scenario sets a fixed ConPTY size, a scrubbed environment, keys, text, bracketed paste, resize, HTTP posts, waits and termination. ConPTY via `windows-sys` is used because REA has no Windows PTY capture.
   - Wave 2 added `whenRaw` to the `terminate` step: the harness waits for output that contains a given text, even across chunks, and terminates in the same iteration. The step records the triggering chunk, the time and raw offset of the termination, and whether a synchronized update was open.
2. **First run, 120x40.** [first-run-120x40](../../../fixtures/terminal/first-run-120x40.json), evidence `2217b26e-49f6-4fdf-8660-c9250c4b0589` (wave 3: two runs, and two of the negative path). Earlier evidence `15cfed00-848f-437a-b3d8-866f96c50475` agrees.
   - Invocation: `claude` with no arguments, interactive, default fullscreen renderer.
   - Preconditions: fresh profile, untrusted workspace.
   - Observed: theme picker ("Let's get started.", 7 options), then the API key dialog with "No (recommended)" focused, then the security notes.
   - Observed: the trust dialog then replaces the onboarding in place, with "No, exit" first and focused. Accepting enters the alternate screen with mouse reporting.
   - Observed: profile writes after each step (settings theme, approved key tail, onboarding flags, workspace trust).
   - Timed rows: evidence `2217b26e`, the same runs; earlier `d79cd721-6084-4323-ad6a-7a245e45b1b0` agrees within the tolerance. The effort notice (row 35) is in the composer's first frame and is erased 9949-9959 ms later. The footer gains " (shift+tab to cycle) · ← for agents" 100-121 ms after the first frame and loses " · ← for agents" 9976-9992 ms after it. `.claude.json` is written once within about 0.2 s of both expiries, removing `fullscreenBootPending`.
   - Negative path: with nothing listening at the proxy address, the app prints "Unable to connect to Anthropic services" and exits 1 before the theme picker. Focus reporting stays set until the console closes. The exit came 464-475 ms after start in wave 3; the fixture records this as observed, not compared.
3. **First run, 80x24.** [first-run-80x24](../../../fixtures/terminal/first-run-80x24.json), evidence `d4582160-bfb4-4178-b9b8-ed7f34971cf9` (wave 3: two runs). Earlier evidence `8fba28b9-c50c-40f9-98f5-4449baaf442a` agrees.
   - Observed: there is no welcome art. A 102-character workspace path breaks by character after 78 characters, so its first row is 79 cells wide including the leading space. The header path is cut with `…` to 76 cells.
   - Observed: neither trust choice label is truncated. The expected truncated label was not observed.
   - Timed rows (rows 19 and 23): evidence `d4582160`, the same runs with the 102-character path. Effort notice erased 9957 ms after the first frame in both runs; suffix added 106-111 ms and erased 9988-9989 ms after it. Earlier `d79cd721-6084-4323-ad6a-7a245e45b1b0`, with a 43-character path, agrees within the tolerance.
4. **Trust decline, 120x40.** [trust-decline](../../../fixtures/terminal/trust-decline.json), evidence `cd3bef0d-7249-4dfe-aa3b-71feb9f69aa5`.
   - Invocation: `claude` under cmd.exe after 45 shell lines, in an untrusted workspace; four launches into one profile.
   - Enter on "No, exit" exits 1, Esc exits 0, and Ctrl+C twice exits 1. All three print "… didn't start because this folder isn't trusted." under the dialog, which stays on the main screen.
   - The shell scrollback is intact and the modes are reset, except focus reporting.
   - Nothing about trust is persisted: `.claude.json` has no `projects` key, and later launches do not write it. The fourth launch, after three declines, shows the dialog again.
   - Negative path: none beyond the three declines; accepting is entry 2.
5. **Relaunch in the accepted workspace.** [relaunch-trusted-workspace](../../../fixtures/terminal/relaunch-trusted-workspace.json), evidence `15cfed00-848f-437a-b3d8-866f96c50475` (second launch).
   - The composer frame appears first, with no first-run screens and no auto-mode notice.
   - The footer and effort rows, the drawn inverse cursor and the modes are recorded.
   - Timed rows: evidence `d79cd721-6084-4323-ad6a-7a245e45b1b0`. Effort notice erased about 9.97 s and agents suffix about 10.0 s after the first frame, which comes about 0.4 s after start.
   - Typing `/exit` opens a menu with `/exit` and `/context`, whose descriptions start at column 32. That column follows the longest available command name, so it holds for the built-in command set only.
   - `/exit` exits 0 and leaves the main screen empty.
6. **Composer editing.** [composer-editing-120x40](../../../fixtures/terminal/composer-editing-120x40.json), evidence `63a758f8-64af-427f-a463-b13f62cf97c7` for the steps and `859ebc3c-f161-4558-ad5d-ab21de1e6a0e` for the timed rows. [composer-editing-80x24](../../../fixtures/terminal/composer-editing-80x24.json), evidence `21a548b5-a58c-4deb-ae20-26ab9fbdd9d2` for the steps and `fb08e78c-7333-4b6a-9611-be42b41879ea` for the timed rows.
   - Invocation: relaunch into a trusted workspace; the mock replies `ok`.
   - The steps ran at two input pacings, two runs each. Pacing A (the pacing of the earlier evidence) submits about 10.3 s after the composer's first frame, after the agents suffix has expired. Pacing B submits about 4.8 s after it, before.
   - Ctrl+J and backslash+Enter insert newlines. Wide characters take two cells. The composer prompt is `❯` and a no-break space; the transcript echo uses an ordinary space.
   - A 3-line paste is inserted inline. A paste with more than two line breaks becomes `[Pasted text #1 +4 lines]` and is expanded on submit.
   - On the wire, the title request (small model) and the main request both carry the expansion wrapped as a blank line, `<pasted_content id="xxxx">`, the pasted lines, `</pasted_content id="xxxx">` and a blank line. `xxxx` is four lowercase hexadecimal digits, the same in both tags and both requests, and different in each of the eight runs. The transcript echo shows the pasted lines without the tags or blank lines.
   - A one-line paste of 800 characters is inserted inline; one of 801 characters becomes `[Pasted text #1]`. Evidence `82100534-43c8-45c7-bf69-de7e880fa94b`.
   - Shift+Enter sent as a win32-input record submits the draft. The kitty sequence `CSI 13;2u` inserts a newline.
   - Ctrl+C clears the draft and arms exit.
   - Timed rows: "ctrl+g to edit in Notepad" is drawn within the 0.2 s onset tolerance of the draft first getting a second line (8-20 ms in the steps; 92-104 ms when Ctrl+J came 13-17 ms after the composer's first frame) and shows for 5.0 s. A second newline does not restart it; it goes at once when the draft returns to one line (Ctrl+C or submit). The effort notice shows again when the hint ends only if it was still showing when the hint displaced it; it then lasts a fresh 10 s. An expired notice does not come back (static reading; in every run here the notice was showing when an editor hint was drawn). "paste again to expand" shows for 8.0 s after a placeholder paste, or until submit.
   - A frame drawn while a request runs has ` · esc to interrupt` in the footer; if the first frame after Enter already holds the reply, that footer is never drawn. In all eight runs a frame came 0.13-0.14 s after Enter, 22-38 ms before the reply. The footer also has ` · ← for agents` while the draft is empty, until about 10.0 s after the first frame. Pacing B kept the suffix through the request and after the reply until 9988-9992 ms; pacing A did not show it after the submit. The fixtures state these indicator and footer values as `timed` rules, compared at each step's own time.
   - 80x24: the draft wraps at 76 cells and the echo at 79. The 140-character run in the 3-line paste starts on its own row at this width. After submit the header has scrolled off the top of the alternate screen.
   - Negative path: an 800-character or two-line-break paste stays inline (no placeholder).
7. **Resize with a draft.** [resize-with-draft](../../../fixtures/terminal/resize-with-draft.json), evidence `d952aba5-dd8e-4af8-a720-4179c4ce58ff` (wave 3: two runs per path length). Earlier evidence `b9993f29-67b4-40a7-8e70-9e4241ac5180` agrees.
   - Going from 120x40 to 80x24 and back rewraps the draft and keeps the drawn cursor at the draft's end.
   - At 80 columns the header path is cut only if it does not fit: a 93-character path was cut, a 27-character one was not. The row above the draft shows the transient Ctrl+G hint or the effort indicator, depending on timing (see entry 6).
   - After exit, all 45 shell lines are present exactly once.
   - Windows Terminal's own reflow is unverified: the harness does not reflow.
8. **Exit paths and renderer toggle.** [exit-paths](../../../fixtures/terminal/exit-paths.json), evidence `b64397ec-7c46-406c-96f9-8dd958dabb5e`.
   - Ctrl+C or Ctrl+D twice exits 0. With a draft, Ctrl+D deletes forward. `/exit` exits 0.
   - Timed rows: evidence `b88abccf-09ef-48b7-985c-d7b8b7a289e4`. "Press Ctrl-C again to exit" is drawn within the fixture's 0.1 s onset tolerance (6-12 ms in these runs) and replaced about 0.81 s after the press. The footer it leaves has the agents suffix only before the suffix expires, about 10 s after the first frame.
   - A key that comes more than 5.0 s after the previous input is preceded by a rewrite of the keyboard, paste and mouse modes. Threshold evidence `7140f01f-598f-4e45-a8c7-f9ff58b04a4a`: gaps of 4.62 and 4.81 s gave no rewrite, gaps of 5.21 and 5.42 s gave it, in both runs. In `b88abccf`, a Ctrl+D 4.97-4.99 s after the previous key had none. The bundle's input reader uses 5000 ms.
   - A forced termination exits 1 and leaves the alternate screen, mouse, paste and keyboard modes set. The next launch falls back to the classic renderer with a notice (entry 9).
   - `/tui classic` and `/tui fullscreen` work offline.
     - Classic draws inline on the main screen and writes `"tui": "default"`.
     - Fullscreen uses the alternate screen and leaves the last classic frame on the main screen. That frame's spinner glyph is an animation frame and varies.
   - The `/exit` and `/tui` menus put their descriptions at column 32.
9. **Forced termination mid-frame.** [forced-kill-mid-frame](../../../fixtures/terminal/forced-kill-mid-frame.json), evidence `750c0244-999e-49fe-88d4-d4eb06c315d0`.
   - Invocation: `claude` under cmd.exe after 45 shell lines, at 120x40. The mock holds the main-model stream (`--manual-ticks`), and the probe releases it one event group at a time. The job is terminated with code 1 by `whenRaw`: on the reply text, or on the first synchronized-update marker after the last event.
   - Observed: in the fullscreen renderer conhost forwards each frame's synchronized-update markers as an empty pair and the frame's content as one later chunk. The first fullscreen frame's pair ends the 76-byte chunk that enters the alternate screen and sets the modes; every later pair, the reply frame's included, is a 16-byte chunk of its own. On the main screen the first one or two frames came as one chunk with the content between the markers (not compared). No chunk ended inside a synchronized update. A kill always fell between whole frames; a torn frame could not be produced through conhost.
   - Left set after the kill: alternate screen, mouse 1000/1002/1003/1006, bracketed paste, 2031, kitty flags 5, modifyOtherKeys 2 and the hidden cursor; focus reporting until the console closes. The title keeps its last animation frame. The 45 shell lines are intact under the alternate screen. The exit status is the killer's.
   - Left in the profile: `fullscreenBootPending` for the killed process, its session files, the prompt in `history.jsonl` and a transcript without an assistant message.
   - Next launch after a kill in the first 10 s: classic renderer on the main screen after a two-row stderr notice; `fullscreenBootStrikes` counts one. After a kill once the boot check turned healthy (10 s after the first frame): fullscreen, no notice.
   - The second strike is entry 11. Not measured: a terminal that keeps the modes across launches (Windows Terminal).
10. **Composer editing in the classic renderer.** [composer-editing-classic-120x40](../../../fixtures/terminal/composer-editing-classic-120x40.json), evidence `cad40f79-973f-48f8-b81e-1f6a70c7f499`. [composer-editing-classic-80x24](../../../fixtures/terminal/composer-editing-classic-80x24.json), evidence `cecf5972-c397-4b3d-9891-e23f8329ded2`.
    - Invocation: `claude` with no arguments in a trusted workspace whose profile ran `/tui classic` in the previous launch (`"tui": "default"` in `settings.json`). Launch 1 is onboarding, launch 2 the switch, launch 3 the steps of entry 6; the mock replies `ok`.
    - Runs: per size, four of launch 3 at the two pacings of entry 6, and two more for the timed rows (launch 3 with early input, launch 4 idle).
    - The switch leaves the alternate screen and mouse reporting and prints "  Switched back to the classic renderer" under the header, followed by the auto-mode paragraph and the composer, drawn inline.
    - The frame is drawn inline on the main screen with no alternate screen or mouse reporting. Rows 0-2 are the header, then two blank rows, a full-width rule, the draft, a rule and one footer row. The draft grows downward and pushes the rule and footer down.
    - The effort notice, the editor hint and the paste and Ctrl+C hints share the footer row. The notice and editor hint are right-aligned to cell 118 (78 at 80x24); the paste and Ctrl+C hints replace the left text. There is no indicator row above the draft.
    - Editing matches entry 6: Ctrl+J and backslash+Enter newlines, two-cell wide characters, an inline 3-line paste and a `[Pasted text #1 +4 lines]` placeholder expanded on submit. Shift+Enter as a win32 record submits; `CSI 13;2u` inserts a newline; Ctrl+C clears the draft and arms exit. The draft wraps at columns − 4, the echo at columns − 1.
    - On the wire: the same two requests and the `<pasted_content id="xxxx">` wrapper as in entry 6, with a different id in each of the eight runs.
    - After submit, the transcript is written in place of the composer and the composer is redrawn below it. At 80x24 the main screen scrolls; the scrollback and screen hold every row once, and a shortened frame leaves the rows below it blank. At 80x24, the request footer with ` · esc to interrupt · ← for agents` (72 cells) puts the effort notice on its own row below the footer.
    - Timed rows match entry 6: editor hint for 5.0 s, then the effort notice for a fresh 10 s; paste hint for 8.0 s; idle effort notice and agents suffix erased at about 10.0 s. The editor hint was drawn 6-22 ms after the key in the steps, and 116-184 ms after Ctrl+J when Ctrl+J came 11-16 ms after the first frame; the paste hint 7-24 ms after the paste. The Ctrl+C hint's expiry was not measured in this renderer.
    - The classic renderer arms no boot check: there was no `.claude.json` write about 10 s after the first frame.
    - Start-up time is recorded as observed, not compared: the first frame of launch 3 came 371-440 ms after start at 120x40 and 377-409 ms at 80x24.
    - Exit: Ctrl+C twice exits 0. The last frame stays on the main screen with its inverse cursor cell, followed by "Resume this session with:" and the resume command. The cursor is visible in column 0 of the next row. Bracketed paste, 2031, the kitty flags, modifyOtherKeys and the title are reset; focus reporting stays set until the console closes.
    - Negative path: a paste with two line breaks stays inline (no placeholder). The 800/801-character limit was not re-measured in this renderer.
11. **Second forced-kill strike.** [forced-kill-second-strike](../../../fixtures/terminal/forced-kill-second-strike.json), evidence `4b60df24-8e76-4d71-b7d8-66d471b5bcea` (wave 3 fix-up: three runs). Earlier evidence `dbb182ec-177b-411e-85ee-8e74796f9194` (three runs) agrees.
    - Invocation: `claude` under cmd.exe after 45 shell lines at 120x40, eight launches into one profile and workspace. A launch is killed (job terminated with code 1) about 2.05 s after its first frame.
    - Launch 2 (fullscreen) is killed. Launch 3 uses the classic renderer with the first notice, and `fullscreenBootStrikes` counts one; it is killed but, being classic, adds no pending entry. Launch 4 is fullscreen again with no notice and is killed.
    - Launch 5 is classic with a second stderr notice: "… fullscreen renderer has repeatedly failed to start on this machine, so it has been turned off here. Run /tui fullscreen to try it again (this also resets after an update)." At 120 columns the terminal wraps it inside "/tui". `fullscreenAutoDisabled` becomes `{version, at, strikes: 2}`, and the strikes and pending entries are removed.
    - Launch 6 is classic with no notice. In launch 7, `/tui fullscreen` writes `"tui": "fullscreen"`, clears `fullscreenAutoDisabled` and relaunches the app: a new process replaces the first one's session files and enters the alternate screen. Launch 8 is fullscreen with no notice.
    - Timing is recorded as observed, not compared. The alternate screen came 456-520 ms after Enter in launch 7 of the fix-up runs and 502-590 ms in the earlier runs; that delay is the new process's start-up. The first version of the fixture stated it as 0.50-0.59 s, which an independent verification (three runs, 432-441 ms) and the fix-up runs did not reproduce. Start-up times (notice about 0.24-0.31 s, first frame about 0.36-0.51 s after start) are likewise observed values; only the order, notice before first frame, is compared.
    - Restored after each clean exit: bracketed paste, 2031, the kitty flags, modifyOtherKeys, the cursor and the title; focus reporting stays set until the console closes. The killed launches leave their modes set, as in entry 9; the killed classic launch never set the alternate screen or mouse reporting. The 45 shell lines are intact.
    - Nothing outside the run's directories changed. Before and after the three fix-up runs, and around the third earlier run, the listings of the probe drive root, the label root, `C:/` and `C:/ProgramData`, the subkeys of `HKCU\Software` and the credential target names differed only by the new run directories. In the fix-up the probe root's modification time also changed, because other agents created directories beside the label root during the batch. The strike state lives in the profile's `.claude.json`.
    - Not measured: the 10-minute and 30-day expiry of pending entries, the reset after an update, and Windows Terminal.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-06, integration under owner delegation: `w2/tip` (`1a6c29d`) was merged into `main` with `--no-ff` as `284630449fd9c4086bc951845389045381d7f1d5`, without conflict. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests.
  - Integrated: entries 1–9 above, with their 9 fixtures under `fixtures/terminal/` and the [conpty-capture](../../../tools/conpty-capture/README.md) harness.
  - These record the comparator's behavior; they are not a Ryuzi delivery. The final verifier confirmed 6 fixtures at `d56f17d` (`6c082fcb-…`) but did not re-measure the first-run `timedEffects`. Resize with a draft and the untimed rows of first run at 80x24 still rest on `c3a837d`, which no verifier has re-measured (wave 2 report, finding 5).
  - Still open: the unchecked Measurement item above (classic renderer, Windows Terminal).
- 2026-12-07, integration under owner delegation: `c02/w3-c02-classic-composer-and-remeasure` (`dd5581d`) was merged into `main` with `--no-ff` as `1da560443a65f9314f830311e3b6b18018e1702f`, without conflict. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests, and every fixture parses.
  - Integrated: entries 10 and 11, with [composer-editing-classic-120x40](../../../fixtures/terminal/composer-editing-classic-120x40.json), [composer-editing-classic-80x24](../../../fixtures/terminal/composer-editing-classic-80x24.json) and [forced-kill-second-strike](../../../fixtures/terminal/forced-kill-second-strike.json), and the wave 3 re-measurement of entries 2, 3 and 7 in their fixtures. The [register](../../../plans/compatibility-register.md) and the M0 exit cell of the [delivery map](../../../plans/README.md) list them.
  - These record the comparator's behavior; they are not a Ryuzi delivery. The final verifier confirmed the three fixtures changed in its round at `dd5581d` (`b0b08127-…`) and rejected none; the other three were accepted in round 2 (`8cde3183-…`) (wave 3 report, outcome table).
  - Accepted with the integration and left for wave 4: `forced-kill-mid-frame.json` still states start-up times as approximate expectations (wave 3 report, finding 7), and relaunch and exit paths rest on runs that checked ancestors only for `.claude`, `CLAUDE.md` and `CLAUDE.local.md`.
  - Still open: the unchecked Measurement item above (Windows Terminal).
