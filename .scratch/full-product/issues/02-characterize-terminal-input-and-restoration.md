# C02: Characterize Terminal input and restoration

ID: C02

Status: ready-for-agent

Milestone: M0

Families: F02

Seams: S2

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: 284630449fd9c4086bc951845389045381d7f1d5 for entries 1–9 below. Later entries: pending.

Blocked by: none. [D0](../../../plans/README.md) is approved.

## Measurement

Launch, paste a multiline draft, resize a focused selector, cancel, exit; repeat in each advertised view.

- [x] Record size, keys, focus, cells, cursor and restored terminal, not just a screenshot after exit. [conpty-capture](../../../tools/conpty-capture/README.md) records the cell grid, cursor, modes, raw output, exit status and directory changes after every step.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.
- [x] Repeat composer editing at 80x24 (entry 6).
- [x] Restate the time-dependent rows (effort notice, agents suffix, editor and paste hints, Ctrl+C hint) as `timedEffects` with measured onset and expiry (entries 3, 5, 6 and 8).
- [x] Time a forced termination against the output of a frame (entry 9).
- [ ] Repeat composer editing in the classic renderer: unverified, not yet measured. Repeat the cases in Windows Terminal itself: blocked, because the console host bundled with Windows Terminal could not be launched from the harness (access denied; see the Limits in the [conpty-capture README](../../../tools/conpty-capture/README.md)).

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
- What each wave 2 run left behind:
  - Profile: `.claude.json`, `settings.json`, one `.claude.json` backup and an empty `sessions/`, plus `history.jsonl`, `projects/<workspace key>/<session>.jsonl` and an empty `projects/<workspace key>/memory/` where a prompt was submitted (entries 6 and 9).
  - Home: the empty `AppData/Local` and `AppData/Roaming` that the probe script creates.
  - Temporary directory: one empty `claude` directory.
  - Workspace: no changes.
  - During onboarding the responder refused `downloads.claude.ai`. No relaunch opened a proxy connection.
- Supersession. The first measurements of entries 4 and 6 ran in workspaces under the account's home directory. Because the comparator walks ancestor directories, it loaded that home's `.claude` rules into its prompt and its skills into the command menu. Wave 2 re-measured both, and the paste length limit, under the conditions above. The new runs agree with every expectation the old ones backed. The fixtures, this ticket and the register cite only the new evidence. The superseded raw captures are no longer cited and are left as they are; their redaction is the owner's decision (D9).
- Entries 2, 3, 5, 7 and 8 otherwise rest on the earlier measurements, whose workspaces lay outside the account's home directory. Those runs checked the ancestors for `.claude`, `CLAUDE.md` and `CLAUDE.local.md` only, not for `AGENTS.md` or `.git`. In the first measurements the home's skills had moved the menu's description column from 32 to 35, so the first versions of fixtures 5 and 8 were wrong; they were corrected before wave 2.
- Two runs of every entry were compared step by step after the listed normalizations: visible rows, inverse cells, buffer, modes, title, process state, file changes, mock requests and proxy requests. Composer editing had four runs per size, two at each of two input pacings. Snapshots that fell inside the interval in which a timed row expired are the only differences; each fixture names them. A step value that depends on elapsed time is written as a `timed` rule with what the runs `observed`, and is compared by the rule.
- Redaction. Copies of profile files in this ticket's captures held the machine host name (`fullscreenBootPending` in `.claude.json`, `pidDomain` in `sessions/`). It was replaced by `<host>` in every evidence directory this ticket cites: the wave 2 directories, and the wave 1 directories of entries 2, 3, 5, 7 and 8 (`15cfed00`, `8fba28b9`, `b64397ec`, `b9993f29`; 12, 6, 54 and 24 files). Each directory's `redactions.json` records the change. Only those profile-file copies changed; `raw.vt`, `chunks.jsonl`, the step records and every other file held no occurrence and are unchanged. No cited directory holds the account name, the account's home path or real-profile content. The captures named in finding 4 of the wave 1 report and other tickets' captures are left to the owner's redaction decision (D9).

### Entries

1. **Capture harness.** `tools/conpty-capture` runs any executable unchanged from a scenario file. A scenario sets a fixed ConPTY size, a scrubbed environment, keys, text, bracketed paste, resize, HTTP posts, waits and termination. ConPTY via `windows-sys` is used because REA has no Windows PTY capture.
   - Wave 2 added `whenRaw` to the `terminate` step: the harness waits for output that contains a given text, even across chunks, and terminates in the same iteration. The step records the triggering chunk, the time and raw offset of the termination, and whether a synchronized update was open.
2. **First run, 120x40.** [first-run-120x40](../../../fixtures/terminal/first-run-120x40.json), evidence `15cfed00-848f-437a-b3d8-866f96c50475`.
   - Invocation: `claude` with no arguments, interactive, default fullscreen renderer.
   - Preconditions: fresh profile, untrusted workspace.
   - Observed: theme picker ("Let's get started.", 7 options), then the API key dialog with "No (recommended)" focused, then the security notes.
   - Observed: the trust dialog then replaces the onboarding in place, with "No, exit" first and focused. Accepting enters the alternate screen with mouse reporting.
   - Observed: profile writes after each step (settings theme, approved key tail, onboarding flags, workspace trust).
   - Timed rows: evidence `d79cd721-6084-4323-ad6a-7a245e45b1b0`. The effort notice (row 35) is in the composer's first frame and is erased about 9.96 s later. The footer gains " (shift+tab to cycle) · ← for agents" about 0.1 s after the first frame and loses " · ← for agents" about 10.0 s after it. `.claude.json` is written in the same interval.
   - Negative path: with no reachable proxy, the app prints "Unable to connect to Anthropic services" and exits 1 before the theme picker. Focus reporting stays set until the console closes.
3. **First run, 80x24.** [first-run-80x24](../../../fixtures/terminal/first-run-80x24.json), evidence `8fba28b9-c50c-40f9-98f5-4449baaf442a`.
   - Observed: there is no welcome art. A 102-character workspace path breaks by character after 78 characters, so its first row is 79 cells wide including the leading space. The header path is cut with `…` to 76 cells.
   - Observed: neither trust choice label is truncated. The expected truncated label was not observed.
   - Timed rows (rows 19 and 23): evidence `d79cd721-6084-4323-ad6a-7a245e45b1b0`, with a 43-character workspace path. Same onset and expiry as at 120x40.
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
7. **Resize with a draft.** [resize-with-draft](../../../fixtures/terminal/resize-with-draft.json), evidence `b9993f29-67b4-40a7-8e70-9e4241ac5180`.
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
   - Not measured: the second strike, which per the bundle turns fullscreen off on the machine, and a terminal that keeps the modes across launches (Windows Terminal).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-06, integration under owner delegation: `w2/tip` (`1a6c29d`) was merged into `main` with `--no-ff` as `284630449fd9c4086bc951845389045381d7f1d5`, without conflict. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests.
  - Integrated: entries 1–9 above, with their 9 fixtures under `fixtures/terminal/` and the [conpty-capture](../../../tools/conpty-capture/README.md) harness.
  - These record the comparator's behavior; they are not a Ryuzi delivery. The final verifier confirmed 6 fixtures at `d56f17d` (`6c082fcb-…`) but did not re-measure the first-run `timedEffects`. Resize with a draft and the untimed rows of first run at 80x24 still rest on `c3a837d`, which no verifier has re-measured (wave 2 report, finding 5).
  - Still open: the unchecked Measurement item above (classic renderer, Windows Terminal).
