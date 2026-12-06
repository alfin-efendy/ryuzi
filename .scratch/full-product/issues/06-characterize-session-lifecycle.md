# C06: Characterize Session lifecycle

ID: C06

Status: ready-for-agent

Milestone: M0

Families: F06

Seams: S4

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Create, continue, fork, export and reopen a disposable Session; repeat with persistence disabled.

- [x] Compare identity, ancestry, effects on parent/files, visible partial history and profile contents after exit. Done in wave 5 for create, continue, resume, fork, chosen session IDs and disabled persistence in print mode, and for the resume picker, `--continue`, `/clear` and `/export` in interactive mode (entries 1–8 below; fixtures in `fixtures/sessions/`). "Visible history" here is the history shown and sent after a resume; a session whose last turn was interrupted is still open (see [Still open after wave 5](#still-open-after-wave-5)).
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.
- [ ] The items under [Still open after wave 5](#still-open-after-wave-5).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Wave 5

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- The comparator binary's pin was checked before the first probe, around each batch and after the last probe; it never changed.
- Profile (`CLAUDE_CONFIG_DIR`), home (`HOME`, `USERPROFILE`), app data, `TEMP`, `TMP` and the workspaces `ws-a` and `ws-b` are new for each run, under one probe root on a drive other than the system drive and outside the account's home directory. Home is the workspaces' parent. Before each batch the driver confirmed that no directory between the probe root and the drive root holds `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git`. The workspaces are empty and not git repositories.
- The environment is built from scratch with a minimal `PATH` without git, `NO_COLOR=1`, telemetry, nonessential traffic and the autoupdater off, `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` and `NO_PROXY=127.0.0.1,localhost`. `HTTPS_PROXY` and `HTTP_PROXY` point at the node's assigned loopback port, where nothing listened (checked before each batch), so any proxied connection was refused.
- A fresh dummy key is supplied and the base URL points at the [loopback mock](../../../tools/mock-provider/README.md). Every Provider request recorded went to the mock. No real credential was used.
- Windows Credential Manager target names (names only) were listed before and after each batch; no target was added or removed.
- Print mode (entries 1–6): stdin empty and piped, stdout and stderr piped, the comparator in a hidden console. Each step starts its own mock answering with that step's reply (`Reply one.`, `Reply two.`, ...), 12 input and 5 output tokens. Steps of one run share the profile and run one after another.
- Interactive mode (entries 7 and 8): [conpty-capture](../../../tools/conpty-capture/README.md) at 120x40 on the inbox pseudo console (conhost) with `WT_SESSION` set, not Windows Terminal itself. The profile's `.claude.json` is seeded with completed onboarding for this version, the key approved and both workspaces trusted; there is no user settings file. `CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL=1`. The mock answers `claude-opus-5-5` requests with `Alpha reply.`, `Bravo reply.`, ... in turn and any other request with `Mock title.`.
- Every case ran twice in separate fresh profiles, and the two runs agreed on every compared value after the normalizations each fixture lists. Transient files (`sessions/{pid}.json`, `.key` files, the temporary directory's file-watch probes) and `.claude.json` backups are observed, not compared ([ADR 0015](../../../docs/adr/0015-compare-persistent-files-not-transient-ones.md)).
- Raw captures, the probe drivers (`_driver/`) and a `REDACTIONS.md` are stored outside the repository under each evidence ID. No capture needed a redaction: the scans for the account name, the host name and the home path found none. In `40ec6394-bef9-4e9b-9ad2-7253ef005182` one copied driver script named the scratch folder under the home directory; that path was replaced by `<user>` and listed in its `REDACTIONS.md`. One picker run whose scenario sent too few Esc keys was terminated by the harness; it left process files naming the host and was deleted before use. It is not evidence.
- Locations come from reading the bundled modules; behavior comes from the runs.

### Entries

1. **Print create.** [print-create](../../../fixtures/sessions/print-create.json), evidence `6eff9fba-7a4a-44a3-8104-c312ecbe6ccb`.
   - Invocation: `claude -p "First prompt." --output-format json` in `ws-a`. Mode: print, piped. Preconditions: empty profile.
   - Static: the session file lives at `{profile}/projects/{projectKey}/{sessionId}.jsonl`; the project key is the working directory with every character outside `[A-Za-z0-9]` replaced by `-`, cut to 200 characters plus `-` and a base-36 hash when longer (`chunk-s76dz0sg.js`).
   - Observed: one fresh UUID is the JSON `session_id`, the `X-Claude-Code-Session-Id` header, `metadata.user_id.session_id`, every record's `sessionId` and the file name.
   - Observed: 24 JSON Lines records (LF, no BOM): request-route, two queue operations, the user record (`parentUuid` null, `entrypoint` `sdk-cli`, content a plain string), nine attachments with an `atis-latch` after the fifth, request shape and two blobs, the request, the assistant, a tenth attachment, `last-prompt`, `atis-latch`, request-route, `cost-state`. The 12 records with a `uuid` form one `parentUuid` chain in file order.
   - Profile after exit: `.claude.json` (no `projects` key), a backup, `plugins/store/...json`, the session file, an empty `projects/{key}/memory/`, an empty `sessions/`. No `history.jsonl`: print prompts are not added to prompt history. Workspace unchanged.
   - Negative path: entries 3 and 5.
2. **Print continue.** [print-continue](../../../fixtures/sessions/print-continue.json), evidence `db244beb-e0a8-444e-9c2c-d1dffcad53f5`.
   - Invocation: `claude -c -p "<prompt>" --output-format json` after entry 1, in `ws-a`, then in `ws-b`, then in `ws-a` again. Mode: print, piped.
   - Observed: in `ws-a`, the same session ID; 10 records appended to the same file (the new user's parent is the previous leaf; a `mode` record only on the first continue); the request carries the full history, and the new user message has no reminder block. `total_cost_usd` is the session's running total (0.000148, 0.000296, 0.000444); `usage` is per turn.
   - Observed: in `ws-b`, with no session there, a new session ID and file under `ws-b`'s key with no history, exit 0 and no notice. `ws-a`'s file is unchanged. A later `-c` in `ws-a` continues `ws-a`'s session, not the newer one in `ws-b`.
   - Negative path: none fails; `-c` without a session starts a new one.
3. **Print resume.** [print-resume](../../../fixtures/sessions/print-resume.json), evidence `b98d523e-092b-4365-bab6-1c329e6d6901`.
   - Invocation: `claude --resume <id> -p "<prompt>"` with the entry-1 ID, an unknown UUID and `not-a-session`, in text and JSON output; the entry-1 ID again from `ws-b`. Mode: print, piped.
   - Static: the print resume checks and messages are in `chunk-jweyq8hm.js`; a non-UUID value is matched against session titles first.
   - Observed: a known ID behaves as entry 2 (same ID, 10 records appended, full history, cumulative cost).
   - Negative path: an unknown UUID prints `No conversation found with session ID: <id>` and LF on stderr; a non-UUID without a matching title prints `Error: --resume requires a valid session ID or session title when used with --print. Usage: claude -p --resume <session-id|title>. Provided value "<value>" is not a UUID and does not match any session title.` and LF. Both exit 1 with empty stdout (also with `--output-format json`), send no request and change no file. In a fresh profile they leave only `.claude.json`, a backup, an empty `sessions/` and an empty temporary `claude/`.
   - Observed: resuming from `ws-b` finds the session made in `ws-a` and appends 11 records to the original file. An `environment` attachment records the working-directory change, and the request ends with an extra system message about it. Only an empty `projects/{ws-b key}/memory/` is added under `ws-b`.
4. **Print fork.** [print-fork](../../../fixtures/sessions/print-fork.json), evidence `bc29ac80-c9e5-4bfc-b106-e9c6a72894eb`.
   - Invocation: `claude --resume <id> --fork-session -p "Second prompt." --output-format json` after entry 1; then `-c -p`; then `-c --fork-session -p`. Mode: print, piped.
   - Observed: a new session ID and a new file of 28 records. The fork copies the parent's 12 records with a `uuid`: same `uuid`, `parentUuid` and timestamp, `sessionId` replaced, copied user records take the new promptId. The copied assistant gains `requestSessionId` = parent ID. That field is the only trace of ancestry. The parent file is unchanged byte for byte through all later steps.
   - Observed: the fork's `last-prompt` names the first prompt of the chain while its `leafUuid` is the new assistant. The cost carries over from the parent (0.000296).
   - Observed: `-c` then continues the fork (the newest file). A fork of the fork (`-c --fork-session`) copies the 16-record chain. The turn-1 assistant keeps `requestSessionId` = first session, and the copied turns 2–3 get `requestSessionId` = the intermediate session.
   - Negative path: entry 5 (`--session-id` with `--resume` without `--fork-session`).
5. **Print chosen session ID.** [print-session-id](../../../fixtures/sessions/print-session-id.json), evidence `00c1ea93-a042-464f-b578-b974a646f9dc`.
   - Invocation: `claude --session-id <uuid> -p "<prompt>" --output-format json` with a fresh UUID, the same UUID again, `not-a-uuid`, with `--resume` with and without `--fork-session`, the same UUID in `ws-b`, and an uppercase UUID. Mode: print, piped.
   - Static: the checks are in `chunk-8wnzpmd9.js`. The in-use check looks for `<id>.jsonl` in the current project's folder and is skipped when `--fork-session` resumes the same ID.
   - Observed: the chosen ID names the session everywhere. It is kept as given, even in uppercase, and is used in the file name. The same ID is accepted in another workspace, which gives two files with one name under two project keys. `--session-id V --resume U --fork-session` forks into `V.jsonl` and leaves `U` unchanged.
   - Negative path: `Error: Session ID <id> is already in use.`, `Error: Invalid session ID. Must be a valid UUID.` and `Error: --session-id with --continue or --resume also needs --fork-session.` (also with `-c`), each with LF on stderr, exit 1, empty stdout, no request and no file change. In a fresh profile they leave only `.claude.json` and a backup.
6. **Print without persistence.** [print-no-persistence](../../../fixtures/sessions/print-no-persistence.json), evidence `17d7389f-f5f6-4faf-9ca5-6fd4cbc507d7`.
   - Invocation: `claude --no-session-persistence -p "First prompt." --output-format json`, then `-c -p`, then `--no-session-persistence -c -p`, then `-c -p`. Mode: print, piped.
   - Observed: the JSON result reports a session ID that is never written, and no `.jsonl` file is created. The project folder and its empty `memory/` are still created.
   - Observed: `-c` afterwards finds nothing and silently starts a new session (S2). `--no-session-persistence -c` reads S2's history and answers as S2, with cost 0.000296, but leaves the file unchanged byte for byte. The next `-c` sends S2's history without that turn, and its cost (0.000296) does not count it.
   - Negative path: `-c` after an unsaved run, above.
7. **Interactive resume picker and `--continue`.** [resume-picker-and-continue-120x40](../../../fixtures/sessions/resume-picker-and-continue-120x40.json), evidence `e3efda01-d101-4207-b561-f98ffb8cb54e`.
   - Invocation: two interactive sessions in `ws-a`, then `claude --resume` (Esc; Space to preview; Enter); `/resume` in a new launch (Esc, then Down and Enter); `claude --continue`; `--continue` and `--resume` in `ws-b`. A separate run (pickerprint) creates only print-mode sessions first. Mode: interactive, conhost 120x40.
   - Static: the picker's empty text is in `chunk-a0n7jvjg.js`. The interactive continue failure text is in `chunk-sk23fbq3.js`, and the exit hint is in `chunk-apeq4vjx.js`. The session-title request asks for JSON with a `title` field (`chunk-7sw1rd8g.js`).
   - Observed: each interactive prompt makes a `claude-haiku-5-5` title request and the turn request. The mock's plain-text reply is not valid JSON, so no title is stored. Each session file holds 30 records (`entrypoint` `cli`, plus `mode`, `permission-mode`, `file-history-snapshot` and a `turn_duration` system record). `history.jsonl` gets one line per prompt.
   - Observed: `--resume` opens a full-screen picker on the alternate screen. It lists the project's sessions newest first, titled by the last prompt, with age, branch and size (KiB, shown as `KB`). The size depends on the run: the records repeat the workspace path, so the fixture compares it only for its form. Down wraps from last to first. Up from the first entry focuses the search field. Space shows a preview with the transcript and `{age} · N messages · HEAD`. Enter shows the transcript in the normal view. The next prompt appends to the same session file with the full history and no new title request.
   - Observed: `/resume` draws the same picker at the bottom of the main view. Enter switches to the chosen session; the launch's own session keeps only a 5-record file. `--continue` opens the session whose file was written last, without a picker.
   - Observed: the picker sets the composer's full mode set: the alternate screen, mouse 1000, 1002, 1003 and 1006, bracketed paste, focus reporting, 2031, kitty keyboard flags 5 and modifyOtherKeys 2. Every `turn_duration` and `local_command` system record has `isMeta` false. Re-measured after verification in `26a23e64-d0ca-4fcc-8312-19c082045acc` (see [Re-measurement](#re-measurement-after-verification)).
   - Observed: after a picker selection the composer's rows 35 (the effort notice) and 39 (the footer's `· ← for agents` suffix) are timed as on a plain launch. Their 10 s timers start at the composer's first frame, which `--resume` draws only after Enter, and a `/resume` selection does not restart them. In a launch where `/resume` was typed, row 35 stays blank afterwards: the command menu took that row and the notice did not come back. Re-measured in `40ec6394-bef9-4e9b-9ad2-7253ef005182` (see [Re-measurement](#re-measurement-after-verification)).
   - Negative path: Esc in the `--resume` picker exits 1 with an empty main screen. Esc in `/resume` shows `Resume cancelled`. `--continue` with no session prints `No conversation found to continue` and exits 1. `--resume` with no session shows `No sessions in this project yet`, and Esc exits 1. Print-mode sessions are neither listed nor continued interactively.
8. **Interactive `/clear` and `/export`.** [clear-and-export-120x40](../../../fixtures/sessions/clear-and-export-120x40.json), evidence `21d76a21-8107-424e-975e-250d78b5b560`.
   - Invocation: one turn, then `/export conv`, `/export conv.txt`, `/export sub/conv.md`, `/clear` and a second turn, then a relaunch with `--continue`. Mode: interactive, conhost 120x40.
   - Static: `/export` is in `chunk-6wm56x2x.js`. With an argument it writes at once, refuses an existing file and appends `.txt` when the name has no extension. Without an argument it opens a dialog (not measured).
   - Observed: `/export conv` writes `ws-a/conv.txt`. It is a plain-text rendering of the transcript with the header (UTF-8, LF, no final LF), wrapped at or before column 80, without the auto-mode notice. `/export sub/conv.md` creates `sub/` and writes no Markdown formatting. Each export's result line, with the absolute path, is also recorded in the session as command records.
   - Observed: `/clear` empties the transcript to `❯ /clear`. The next prompt gets a new session ID and file, and a new title request. Its first request holds the `/clear` command record but none of the old session. The old file is kept. `history.jsonl` records `/clear` under the old ID. The exit hint and a later `--continue` name the new session, and `--continue` shows `/clear` and the new turn.
   - Observed: rows 35 (the effort notice) and 39 (the footer's `· ← for agents` suffix) are timed. They expire about 10 s after the composer's first frame, whether or not `/clear` came before that, so the `/clear` step shows them only when it comes early. The `/clear` system record has `isMeta` false; only the caveat user records have `isMeta` true. Re-measured after verification in `26a23e64-d0ca-4fcc-8312-19c082045acc` (see [Re-measurement](#re-measurement-after-verification)).
   - Negative path: `/export conv.txt` onto the existing file prints `Couldn't export conversation: the file already exists · run /export to overwrite it` and leaves the file unchanged.

### Re-measurement after verification

An independent check of the first commit rejected four values in entries 7 and 8, all now corrected:

- Entry 7 listed only the alternate screen and mouse modes for the picker; the full set now matches the composer's.
- Entry 7 described the `turn_duration` record as `isMeta`.
- Entry 8 gave the `/clear` step's row 39 as a fixed value. Rows 35 and 39 are timed: a `/clear` entered before the expiry still shows the effort notice and the suffix.
- Entry 8 described S2's `local_command` record as `isMeta`.

Evidence `26a23e64-d0ca-4fcc-8312-19c082045acc` holds the re-measurement, under the probe conditions above, in a fresh probe root. The first runs' driver was reused with the same scenarios; only its probe root and labels changed, and one shorter-wait scenario was added:
- Two more runs of the picker case and two of the `/clear` and `/export` case. They agreed with each other and with the first runs on every compared value, apart from the animated logo cells, the hidden cursor, timed rows and run-specific paths.
- Two `/clear` runs with shorter waits. `/clear` came 3358 and 3440 ms after the composer's first frame. Both rows still showed after it and were erased within (9911, 10019] and (9923, 10031] ms after that frame (observed between 100 ms snapshots; compared only within the 9.5 to 10.5 s tolerance).

The same check found the entry 1 record list one attachment too long; it now lists nine attachments before the request and ten in all. The probe conditions now name the node's assigned port instead of a fixed number.

A second independent check rejected one value in entry 7, now corrected:

- The `/resume` step of launch 6 gave the picker's sizes as `173.2KB` and `167.1KB`. The size depends on the run, because the session records repeat the workspace path. The check's run used a longer probe root and showed `167.2KB`. Both rows now use `{size}`, which is compared only for its form, and the observed sizes are kept in a `sizeObserved` note.
- The same check asked which form the fixed values of rows 35 and 39 are in launch 5 step 2 and launch 6 steps 2 and 4. Its run made launch 6 step 4 about 5 s after the composer's first frame and still showed the suffix, which the fixture gave as expired. These rows are now `timedRows` with both forms, backed by a `timedEffects` block, as in `clear-and-export-120x40.json`. Row 35 in launch 6 steps 2 and 4 is now given as blank.

Evidence `40ec6394-bef9-4e9b-9ad2-7253ef005182` holds the second re-measurement, under the probe conditions above, in a fresh probe root. The picker scenario is unchanged; only the probe root and labels changed.
- Two more runs of the picker case, one with a 45-character workspace path and one with 89 characters. They agreed with each other and with the four earlier picker runs on every compared value, with `{size}` compared for its form. The exceptions were the animated logo cells, the hidden cursor and, against the first run, the known launch 7 record order. The sizes grew by exactly 23 bytes (S1) and 26 bytes (S2) per extra character of the workspace path: 167.1KB, 167.1KB and 168.1KB for S1 at 44, 45 and 89 characters.
- Two `pickertimed` runs: a `--resume` picker held 6 s before Enter, and a `/resume` selection made at once, each followed by a snapshot every 100 ms. After the held picker, both rows were erased within (9943, 10052] and (9956, 10064] ms after the composer's first frame, which came 6480 and 6488 ms after the launch. After the quick `/resume` selection, which came 668 and 656 ms after the first frame, the suffix was erased within (9992, 10108] and (9991, 10098] ms after it. These times are observed between 100 ms snapshots and compared only within the 9.5 to 10.5 s tolerance.

### Still open after wave 5

- A session whose last turn was interrupted or whose process was killed mid-write: the visible and sent history after resume, and recovery of a partly written file.
- Resume by session title (one match, several matches), `--resume` without a value in print mode, and typing a search term in the picker; `ctrl+a`, `ctrl+b` and `ctrl+r` (rename) in the picker.
- `/export` without an argument (the dialog and its overwrite path), absolute and `..` paths.
- Interactive forks, and `--session-id` or `--no-session-persistence` in interactive mode.
- Sessions in a git repository (branch shown in the picker), and a working directory whose project key exceeds 200 characters.
- A session-title request answered with valid JSON, and where that title is shown.
- Windows Terminal itself (moved to [P50](64-close-the-release-scope-against-evidence.md); conhost is the comparison terminal until then).
