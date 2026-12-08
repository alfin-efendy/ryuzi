# P04: Discover and dismiss a command or mention

ID: P04

Status: ready-for-agent

Milestone: M1

Families: F02, F03

Seams: S2

Requires gates: D0

Predecessors: P03

Clearance: recorded

Integrated: 219958a52c8e7c2fbb5ae152d305de3462b49396 for the eight recorded entries, in both renderers at 120x40 and 80x24: the command menu, filtering and aliases, dismissal and negative paths, user and project commands, the @ list, the @ list in git, the classic renderer and session-file status, each with the rows its clearance masks or narrows (skill, plugin, MCP and agent rows, submitted-mention payloads, the effects of listed commands other than /exit and /tui, and the fixed argument rows after a completed name). C03's wave 7 fixtures, with which P04 was never compared (D29), and every other entry: pending.

Blocked by: [Milestone entry](../../../plans/README.md); [P03: Edit a draft and leave the terminal clean](18-edit-a-draft-and-leave-the-terminal-clean.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). Wave 8's entries (ADR 0032's default-renderer fixtures, ADR 0038's hidden, hosted and /color commands, wave 7 findings 10 and 5): D0 Approved, P03 integrated at `219958a`, contracts in the fixtures and ADRs their clearances cite.

## Delivery

- [x] Filter and invoke a supported alias/argument; dismissal restores the draft and focus. An unavailable command cannot be invoked through a stale selection.
- [x] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md), [C03](03-characterize-command-and-mention-discovery.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P03](18-edit-a-draft-and-leave-the-terminal-clean.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-07, workflow under owner delegation: the eight recorded entries pass the 8 tests in `tests/terminal_discovery.rs` on `p04/w7-p04-slash-menu-and-mentions`. They also pass the menu's unit tests. They cover:
  - the command menu in the fullscreen renderer at 120x40 and 80x24: its order, selection, wrap-around, window, description column and wrapping;
  - filtering, Tab with the argument hint, and aliases; Enter on /exit, /quit and /tui;
  - Esc in a filtered menu, the no-match row, unknown commands, a lone '/', and `--disable-slash-commands`;
  - user commands from the profile's `commands/` and project commands from `.ryuzi/commands/`;
  - the @ list:
    - outside git, and in a repository, a subfolder and a worktree;
    - with folders, ignored and binary files, line ranges, spaced paths and a file outside the workspace;
  - both lists in the classic renderer at 120x40 and 80x24;
  - no session files (ADR 0015).

  The tests run in the pseudo-console lane, which the default run ignores. The delivery boxes stay unchecked because masked rows still wait:
  - skill, plugin and MCP rows;
  - agent mentions with absolute paths, until C03's check;
  - submitted-mention payloads (M2);
  - running listed commands other than /exit and /tui, which belongs to each command's own entry.

  This is not integration.
  - Commits:
    - `46f10e1ff12b7b4a6ff0e3f97519f4e711b703b2` (clearance);
    - `21c69f4375b4e75da231ff4ef90b1282494c3c0b` (failing tests);
    - `ea057392c4466399748e239c9cf86420ee79247f` (implementation);
    - `63e3890855d73532cc8b8be621f4c4ebdede9b70` (a test of the @ list's breadth rows, written after the implementation);
    - `0b465e995a9b5aa8f61136c96dcc1e0c003c3f08` (failing tests for run 1's differences);
    - `381e36786d7e84b89965b02afdb850519d34fb66` (their fix);
    - `966f612a6a5eda1fab7256a6d88c2b5700b92dc2` (a failing test for run 2's difference);
    - `2fa6c37b61325b5b5d954aa6da104dc2f7ca0e96` (its fix).

    The branch starts at `main` `b04ea3c70b40baa9b8b2def7db4ab76cf3b28c4b`.
  - Test first:
    - At `21c69f4` the pseudo-console tests failed against P03's composer, which had no menu and no @ list.
    - `ea05739` corrected two expectations. /cd sorts before /clear in the middle window. For '/ren', the description pass also finds /tui, by 'renderer'. The comparator shows both (evidence `86d3c667`, menu120 walk and 'rename').
    - At `0b465e9` the four new menu unit tests failed against `63e3890`, and so did the 80x24 test's three-Down step.
    - At `966f612` the label test failed against `381e367`.
  - P03 regression: with the menu in place, `exit_paths_under_cmd` saw the classic menu drawn mid-typing, because P03's console reader passed text typed in one write on in pieces. The reader now waits on the console handle and reads every queued record before drawing, so text typed in one write is drawn once, as the comparator draws it. P03's tests pass with this change, the timed ones included.
  - Checks at `2fa6c37`:
    - `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass. That run has 141 unit tests, 23 root tests, 1 version test, 25 print tests and 1 shell test; the pseudo-console tests are ignored.
    - Under the serial lock, `cargo test --locked --test <file> -- --ignored --test-threads=1` passes all 44 ignored tests: the 8 discovery tests, P03's 5 exit and 8 composer tests, P02's 11 shell tests, the 11 help tests, and the live print test against the local Ollama server on 127.0.0.1.
    - The test root and temporary folder were under the probe root, outside the home directory.
    - `tools/` is unchanged from `main`.
  - Differential, evidence `86d3c667-25d8-4a77-8be6-a7c8105f2cb4`.
    - Setup: both programs ran from fresh probe roots with:
      - a scrubbed environment;
      - seeded onboarding and trust;
      - `NO_COLOR`;
      - a refusing loopback logger as proxy and base URL.

      The comparator's hash was checked before the first probe and after the last.
    - There were 14 cases:
      - the menu at 120x40 and 80x24;
      - dismissal, timed;
      - `--disable-slash-commands`;
      - the @ list at 80x24, its file kinds and its breadth rows;
      - git, a git subfolder and a git worktree;
      - the classic renderer at 120x40, with the @ list on its own, and at 80x24;
      - session-file status, timed.
    - The cases that compare the built-in rows give both programs a 30-character user command, so that both description columns are 38.
    - Compared, after the ADR 0001 and ADR 0005 substitutions:
      - every row below the header and above the mode footer;
      - the drawn cursor;
      - the walk order;
      - the fullscreen windows, keyed by the selected entry;
      - history entries;
      - what each run left.
    - Masks:
      - skill rows and windows holding them;
      - indicator counts that include the 17 skills;
      - the /fast and /model descriptions (M2);
      - agent rows (M6);
      - the effort notice and mode footer (ADR 0018);
      - tied files and the config folder's place in a directory listing;
      - in the cases without the anchor, the description column. Each program sets it from its own longest name: the comparator's 32 comes from a bundled skill, and Ryuzi's 23 matches the clearance.
    - Run 1 (`ea05739`) found two differences, both fixed in `381e367`:
      - The comparator fills the five-row window from above when the two-row entry below does not fit (menu120 walk06 '/bug' and walk51 '/subtask'; menu80 walk03 '/background').
      - The comparator holds the description column at two fifths of the width plus 4: 36, not 38, at 80 columns.

      `381e367` also takes the classic list's size from the comparator: half the screen, at least six rows, at most three fewer than the screen, padded with blank rows. That rule was read from the reference module, as data, while explaining the window. Padding is blank rows, so no capture at 120x40 or 80x24 can show it; it rests on unit tests.
    - Run 1 also showed the comparator offering the profile's `commands` folder and the anchor command by absolute path in the @ list (gitsub120 'leaf', classic120 '@src'). This comes from the probe's anchor in the profile, so runs 2 and 3 leave the anchor out of those cases. It is not characterized.
    - Run 2 (`381e367`) found one difference, fixed in `2fa6c37`: the comparator cuts a label too long for the held column from its start ('…qx-differential-column-anchor').
    - Run 3 (`2fa6c37`) matched every compared observation: 117 steps match, 147 are masked and none differ. The walk orders match over 70 entries at 120x40, 6 at 80x24 and 25 in the classic renderer.
    - The dismissal case (`2fa6c37`, under the serial lock) has 6 steps that match, 14 masked and none that differ. Its history entries are the same: '/he', '/nosuchcommand', '/' and '/quit'.
    - File effects:
      - Every Ryuzi profile held only its seed, plus `history.jsonl` where a draft was submitted or cleared.
      - Every temporary folder held only the empty `ryuzi\`.
      - The logger saw no connection during any Ryuzi launch.
      - Credential Manager target names did not change.
  - Session-file status, observed and not compared (ADR 0015). Evidence `86d3c667`, status120 runs 2 and 3 at `2fa6c37`. The comparator rewrote `sessions/{pid}.json`:
    - to 'waiting' ('dialog open') 69.0-80.4 ms after the /help Enter write;
    - to 'idle' 101.6-108.8 ms after the Esc write;
    - with a new session id 45.0-52.9 ms after the /clear Enter write;
    - and removed it 29.5-35.2 ms after the exit's last Ctrl+C.

    Each delay includes the harness's start-up, a few milliseconds. Ryuzi wrote no `sessions/` folder. The rewrites around a submitted prompt, a project command and an agent mention were not observed, because no mock model ran. They stay with the fixture's own evidence.
  - Unverified:
    - skill, plugin and MCP rows;
    - agent rows, and agent mentions with absolute paths, until C03's check (M6);
    - submitted-mention payloads (M2);
    - the /fast and /model descriptions (M2);
    - the effort notice and mode footer (ADR 0018);
    - hosted-service wording in descriptions;
    - running listed commands other than /exit and /tui, including the /help panel, /clear, /rename and /color;
    - /upgrade and /extra-usage, an open scope decision;
    - the order of tied files;
    - the comparator's absolute-path @ entries for profile commands;
    - classic list sizes on screens smaller than 80x24, which have unit tests only;
    - session-file rewrites around a submission.
  - For C03: in slash-menu-120x40's window note, "moves up" reads as filling the window from above. The fixtures show neither the column held at two fifths of the width nor the label cut from its start, because none of their names is long enough.
- 2026-12-07, workflow under owner delegation, fix round after the wave 7 checks of `bfb500f`. The parity check found a mismatch (evidence `c3e1fd9c-be4a-4b61-b9fa-56776d12bb29`), and the standards and spec checks asked for changes. This is not integration.
  - Commits, on top of `bfb500f00b133df55940de692c16f11ae30c0848`:
    - `5766e72390ef6ff7b46e596142d9d1cf336c8a3d`, a refactor that changes no behaviour (the 141 unit tests pass before and after):
      - the shell gives the composer the @ list's paths through a `Paths` port, so the composer no longer imports the files adapter;
      - a command list may have nothing selected.
    - `73b2d2bb2d95d08196967972b90b50219028492b` (failing tests): eleven new unit tests fail against `5766e72`. Stubs of `is_name`, `leads` and `suggest` let them compile.
    - `c9258d9800dce8ab78870bd18c60ac8a55f72914`, the fix. It also corrects one expectation of the new view test: the draft is on row 21, not row 20.
    - `44b8636db0ccf03258548044f0232a3bfa189002` (failing tests): two view tests fail against `c9258d9`:
      - a new scroll test;
      - the overlap test, whose entries move to the comparator's rows in ov80. With a blank row before each entry, e1 is on row 6 and e5 on row 14. The sixth entry falls on the hidden row above the list.
    - `65cea02621fd7776308b190a34d587f7d1a4efdc`, their fix.
    - `9be2720bb4d6b4643d70aee7da816b4f613136b8` (failing test): one command test fails against `65cea02`.
    - `294469d71f83b8bcbc4decce9094e174d867e496`, its fix.
    - The records commit that adds this comment.
  - Parity, as evidence `c3e1fd9c` found it. Each item is now fixed and unit-tested. Each was compared again in evidence `53c4d5d6-7b7c-4025-890e-19ceada82ab2`, where none of its steps differs:
    - M-a: Esc on the no-match row. The row now takes no key: Esc arms 'esc again to clear', which the row hides, and a second Esc clears the draft. The row stays.
    - M-b: a query that matches only through the fuzzy score. The first match is now selected only when the query leads it, by the comparator's rule. Otherwise nothing is selected: Down selects the first match, Up the last, Tab completes the first, and Enter submits the draft as typed.
    - M-c: '//dep' opens no menu. A word after '/' with any character other than ASCII letters, digits, '.', ':', '-' and '_' opens none.
    - M-d: an unknown name gets '. Did you mean /x?' for the nearest name or alias within two edits, and its arguments get a second entry, '∷ Args from unknown skill: …'.
    - M-e: the history skips a draft equal to the last entry the session added.
  - Standards:
    - Blocking, the menu drawn over transcript rows: an open list now hides the transcript rows it covers and the row above its first row, and moves nothing. The comparator at 80x24 also scrolls the header away with the transcript once the rows above the notice row are full, and puts a blank row before each entry. Ryuzi does both now (`65cea02`). ov80, ov80x7 and ov80x9 match.
    - Argument hints and aliases that had been read from the reference: every built-in name and alias was typed in the comparator (hints120). Three hints were wrong and are fixed:
      - /auto-mode-setup has none;
      - /focus has none;
      - /resume and /continue have '[session ID or search term]'.

      The 'share' alias belongs to /bug, not /feedback. /effort's hint lists the active model's effort levels and is left out until M2 (ADR 0018). The other 80 of the 81 hint rows (62 names and 19 aliases, each typed with a space) match. So do the selected labels of all 19 alias filters, six of them up to where each program's column cuts the label.
    - A filtered entry shows its first alias that the query starts, also when its name starts with the query too: '/plugin (plugins)' for '/pl' and '/background (bg)' for '/b' (letters). Ryuzi had left the alias out there; `294469d` fixes it.
    - Stale clearance conditions: P04.json and P04-classic-renderer.json now state the rules the code follows:
      - the window that fills from above;
      - the column held at two fifths of the width plus 4;
      - the label cut from its start;
      - the classic size: half the screen, at least six rows, at most three fewer than the screen, padded.

      They cite evidence `86d3c667` and are queued for C03 below. The classic size bound on small screens is not claimed.
    - Composer I/O: the composer no longer reaches the files adapter. The workspace index is still read synchronously on the UI thread when the first @ query needs it. That is unchanged in this round and stays an open finding.
    - Hosted-service wording is proposed for decision below.
    - The untracked, empty `src/adapters/input/tui/menu.rs` in the main checkout was left untouched. The Integrate phase must remove it before merging, because this branch adds that file.
  - Spec:
    - The user-visible strings that had no characterization are now covered:
      - hints and aliases: compared in evidence `53c4d5d6` (hints120) and queued for C03;
      - the registry tie order: compared over 34 classic filters (letters), 32 of which match, and queued for C03.

      The one tie difference is left out and listed as unverified.
    - Stale conditions: as above. The source lists now name `terminal.rs` and `draft.rs` where they apply, and `command.rs` for the suggestion.
    - C03's wave 7 fixtures are pending. They are on branch `c03/w7-c03-agent-rows-and-menu-keys` (`99957ec`, `de0caff`): menu-keys, mention-keys, and menu-and-mention-list at 40x20, 60x20 and 70x24. They are not on `main`. P04 neither relies on them nor claims them, and its entries are to be checked against them once they are integrated.
  - Differential, evidence `53c4d5d6-7b7c-4025-890e-19ceada82ab2`:
    - Setup: the same as `86d3c667` and `c3e1fd9c`:
      - fresh run folders under one probe root;
      - a scrubbed environment;
      - seeded onboarding and trust;
      - `NO_COLOR`;
      - the refusing loopback logger as proxy and base URL;
      - a dummy key;
      - one comparator warm-up launch.

      The comparator's SHA-256 matched before the first probe and after the last.
    - New cases:
      - ma120 and macl120: Esc on the no-match row, in each renderer;
      - mb120 and mbcl120: fuzzy-only queries, in each renderer;
      - md120: near misses and arguments;
      - ov80, ov80x7 and ov80x9: the list over 6, 7 and 9 transcript entries at 80x24;
      - hints120: every name and alias with a space, and every alias as a filter;
      - letters: 34 classic filters, with the comparator's bundled skills off except three.
    - Reruns of `c3e1fd9c`'s cases on `294469d`: dismiss120, nm120, near120, dup120, slash120, slashcl120, mid120, mid2120, extra120, menu80, classic80 and classic120.
    - Masks are those of `c3e1fd9c`: skill rows and offsets, indicator counts, the /fast and /model descriptions, the effort notice and mode footer, the resume hint, and identity rewrapping.
    - Results:
      - No compared step differs in two runs each of ma120, macl120, mb120, mbcl120, md120, ov80, ov80x7 and ov80x9, or of the six mismatch cases (dismiss120, nm120, near120, dup120, slash120, slashcl120). The same holds in one run each of mid120, mid2120, and menu80 with and without the comparator's skills.
      - hints120 and letters ran once in the comparator and were compared with Ryuzi's run on `294469d`. hints120 differs only in /effort's hint. In letters, 32 of 34 filters match over the entries both programs drew, with skill rows left out; in 6 of them a label is cut at another cell because the columns differ. The other two:
        - '/co': /plugin, matched in the comparator by 'Claude Code' in its description (ADR 0001);
        - '/to': /diff's place, which is not claimed.
      - History entries are equal: dup120 '/he', '/xyzzy', '/he'; dismiss120 '/he', '/nosuchcommand', '/', '/helx', '/quit'; ma120 '/zzq' once for three clears; md120 every submitted draft with its arguments.
      - The window model holds for both programs over 93 fullscreen positions at 80x24, and over 79 classic positions with the comparator's skills off.
      - The remaining step differences are the known ones:
        - extra120's /upgrade refusal (open decision);
        - in classic80 and classic120, the Tab after ten Downs on '/he' and the steps that follow from it. There the comparator's longer list, with its skills, makes Tab complete /help where Ryuzi's completes /tasks, as in `c3e1fd9c`.
    - Hygiene:
      - The logger saw no Ryuzi connection.
      - Credential Manager target names did not change.
      - Raw captures are only in the evidence folder.
  - Checks at `294469d`. RYUZI_TEST_ROOT, TEMP and TMP were under the probe root for every run.
    - `cargo fmt --check`: clean.
    - `cargo clippy --all-targets --locked -- -D warnings`: clean.
    - `cargo test --locked`: passed. That is:
      - 154 unit tests;
      - cli_root 23, cli_version 1;
      - print 25, with 1 ignored;
      - terminal_shell 1, with 11 ignored;
      - terminal_composer, terminal_discovery, terminal_exit and terminal_help all ignored.
    - The ignored pseudo-console and live tests, `cargo test --locked --test <file> -- --ignored --test-threads=1`, ran under the serial lock (20:38:07 to 20:46:42). Each passed:
      - terminal_discovery: 8 passed;
      - terminal_exit: 5 passed;
      - terminal_composer: 8 passed;
      - terminal_shell: 11 passed;
      - terminal_help: 11 passed;
      - print: the live lane against the local Ollama server, 1 passed.

      Their outputs are in evidence `53c4d5d6` (`reports/ignored-*.txt`). No fixture or test expectation was weakened.
  - Queued for C03 (characterize), each a comparator observation outside the fixtures:
    - Esc on the no-match row, in both renderers;
    - the selection rule for filters that do not lead their first match, with Up, Down, Tab and Enter from no selection;
    - no menu after a second '/';
    - the near-miss suggestion and the 'Args from unknown skill' entry;
    - history.jsonl skipping a repeat within a session;
    - the argument hints and aliases of the built-in commands;
    - the registry tie order, including /diff under '/to';
    - the fullscreen transcript under an open list and when it overflows;
    - from `86d3c667`:
      - the window filling from above;
      - the column held at two fifths of the width plus 4;
      - the label cut from its start;
      - the classic list's size on small screens.
  - Proposed for the next decision round (an owner decision, not this ticket's): hosted-service commands. /login and /logout name an Anthropic account; /feedback sends to Anthropic; /mobile shows the 'Claude mobile app'; /radio plays 'Claude FM'; /upgrade needs a subscription; /extra-usage is hosted. The options are to keep the recorded wording, reword it in Ryuzi's identity, or leave the commands out. The number is the next free one, D29 if it is still free. Until then Ryuzi lists the first five as recorded, reports /upgrade and /extra-usage as unknown, and none of this is claimed.
  - Unverified:
    - skill, plugin and MCP rows;
    - agent rows, and agent mentions with absolute paths (M6);
    - submitted-mention payloads (M2);
    - the /fast and /model descriptions and /effort's hint (M2, ADR 0018);
    - the effort notice and mode footer (ADR 0018);
    - hosted-service wording, and /upgrade and /extra-usage (proposed decision);
    - running listed commands other than /exit and /tui;
    - the order of tied files;
    - /diff's place among description matches under '/to';
    - the comparator's absolute-path @ entries for profile commands;
    - classic list sizes on screens smaller than 80x24 (unit tests only);
    - session-file rewrites around a submission;
    - the synchronous workspace index on the first @ query;
    - C03's pending wave 7 fixtures.
- 2026-12-07, workflow under owner delegation, second fix round. The parity check of `a772993` found a mismatch (evidence `72a1d676-6f4f-438c-959e-441df441dbe5`).
  - Commits, on top of `a772993e04c89108a7ef2c6c08bad000ee0ba084`:
    - `8179f07818e85d73418447d67d8095a73d27b868`: a refactor. Each transcript entry gets a kind, notice or row, so that a notice can be drawn after its glyph. Behavior does not change. The existing tests pass with their expectations rewritten to the new type, and their text is unchanged.
    - `283076001f99da138e962872130c09cb5c62ea8e`: the failing tests. Nine failed at this commit. One new test, `an_alias_that_names_another_command_completes_the_entrys_own_name`, already passed, because it pins the exception to the alias rule. Clippy also failed at this commit on one test line (`cloned_ref_to_slice_refs`); the next commit fixes it.
    - `30ba02d49c8208c08de8bbbfeff9c33a1cfc3b6d`: the fix.
  - Correcting a test from this round: in `2830760`, a wrap test expected the space after an exactly full row to start the next row. long80's second arguments notice in `72a1d676` shows that space dropped, so `30ba02d` replaces that test with `hard_wrapping_drops_the_space_after_a_full_row`. The replaced test was written in this round; no fixture or earlier test was changed.
  - Parity, item by item as `72a1d676` found it:
    1. Tab on a filter led by an alias. Fixed: Tab now writes the alias the entry shows, as Enter already recorded it in history.jsonl. In evidence `d857c358-632c-476b-b7df-53086169d931` (atab120, two runs), 25 of the 26 drafts after Tab equal the comparator's; in `72a1d676`, all 26 differed. The other, '/chec', is led in the comparator by its bundled skill row '/doctor (checkup)', which Ryuzi does not ship (P04.json). In hint120 all 19 alias Tab drafts are equal.
    2. The comparator's hidden built-ins listed by exact name. Not changed, and narrowed out of `P04-filter-and-aliases.json`. Whether Ryuzi carries them is an owner question (proposed below).
    3. '/EXIT' with the menu closed. Fixed: a typed name finds a command only in its own case. In `d857c358` (case120, two runs), no compared step differs.
    4. Notices and the no-match row wider than the screen. Fixed:
       - notices wrap at the width less ten cells, under the glyph, with later rows two cells in;
       - the no-match row wraps at the width less four cells;
       - in the classic renderer, the no-match row is followed by one blank row fewer than the list's size.

       In `d857c358`, no compared step differs in long80 (two runs) or long120. In the new case longcl80 (long80's steps in the classic renderer, two runs), every step through Esc on the no-match row matches, including its two rows and the blank rows below them. After the next Enter the comparator draws the frame again from the top, and Ryuzi does not (below). The notice rows are equal once aligned on the first notice.
    5. Fixed argument choices listed as rows after a completed name (/tui, /mcp, /plugin, /config and others). Not implemented, and narrowed out of `P04-filter-and-aliases.json`. Queued for C03.
  - Differential, evidence `d857c358-632c-476b-b7df-53086169d931`, Ryuzi at `30ba02d`:
    - The comparator's sha256 was `22c67de30d21ccd540329b9c81d045f023338be79ebfbce700be8656bae44a9a` at 21:41:37, before the first probe, and at 21:47:24, after the last.
    - Runs:
      - Comparator: longcl80, two runs. Its other runs are `72a1d676`'s.
      - Ryuzi: longcl80, atab120, case120 and long80, two runs each; long120, hint120, nm120, nr120, ov80x8 and fz120, one run each.
      - Ryuzi, for regression, one run each: dismiss120, near120, classic80, menu80, mention80 and dup120.
    - Results:
      - atab120's differing steps fell from 58 to 16, and hint120's from 53 to 18. What remains is narrowed: the argument rows, labels cut at columns 32 and 23 (P04.json), the /doctor skill row, and /effort's hint.
      - nm120, ov80x8, fz120, dismiss120, near120, menu80, mention80 and dup120 differ in no compared step.
      - classic80 (he-tab and tab-bs) and nr120 (the /add-dir dialog and what follows it) differ in the same steps as in `72a1d676`.
      - history.jsonl is equal in 19 of 20 pairs. The exception is nr120's '/add-dir', as in `72a1d676`.
      - The profile, temporary directory and home of every Ryuzi run hold only the seed, history.jsonl and the empty `ryuzi/`.
    - Hygiene:
      - The logger saw two refused CONNECTs from the comparator and none from Ryuzi.
      - The 41 Credential Manager target names did not change; only names were compared.
      - No redaction was needed, and the scan for the account, host and home found nothing.
  - Checks at `30ba02d`. RYUZI_TEST_ROOT, TEMP and TMP were under the probe root for every run.
    - `cargo fmt --check`: clean.
    - `cargo clippy --all-targets --locked -- -D warnings`: clean.
    - `cargo test --locked`: passed. That is:
      - 164 unit tests;
      - cli_root 23, cli_version 1;
      - print 25, with 1 ignored;
      - terminal_shell 1, with 11 ignored;
      - terminal_composer, terminal_discovery, terminal_exit and terminal_help all ignored.
    - The ignored pseudo-console and live tests, `cargo test --locked --test <file> -- --ignored --test-threads=1`, ran in a scrubbed environment under the serial lock (21:49:02 to 21:57:37). Each passed:
      - terminal_discovery: 8 passed;
      - terminal_exit: 5 passed;
      - terminal_composer: 8 passed;
      - terminal_shell: 11 passed;
      - terminal_help: 11 passed;
      - print: the live lane against the local Ollama server, 1 passed.

      Their outputs are in evidence `d857c358` (`reports/ignored-*.txt`). No fixture or earlier test expectation was weakened.
  - Queued for C03 (characterize), each a comparator observation outside the fixtures:
    - Tab writing the alias an entry shows (`72a1d676` atab120 and hint120; `d857c358` atab120 and hint120);
    - a name in other capitals submitted with the menu closed (`72a1d676` and `d857c358`, case120);
    - notices and the no-match row wider than the screen, in both renderers (`72a1d676` long80 and long120; `d857c358` long80, long120 and longcl80);
    - the fixed argument rows after a completed name (`72a1d676` args120 and hint120);
    - the hidden built-ins' rows, if the decision keeps them (`72a1d676` hidden120).
  - For the later P03 classic cycle that [ticket 64](64-close-the-release-scope-against-evidence.md) tracks under ADR 0030, not for P04:
    - In the classic renderer, a frame that has grown taller than the screen may shrink back to fit, as after the no-match row or the menu closes over a long transcript.
    - The comparator then clears the screen and draws the frame again from its top, header first. Ryuzi keeps the scrolled rows (`d857c358`, longcl80 b-enter and d-esc, two runs).
    - The P04 classic and dismissal clearances do not claim it.
  - Proposed for the next decision round (an owner decision, not this ticket's): the comparator's hidden built-ins.
    - The comparator lists them only when the query is exactly their name, in any case: /agents, which shows '/agents (removed)' and says on Enter that the wizard has been removed, plus /heapdump, /pro-trial-expired, /workflow-launch-exec, /__remote-workflow and /sandbox (`72a1d676` hidden120).
    - The options are to carry them as the comparator does, to carry only some, or to leave them out.
    - The number is the one after the hosted-service proposal above. Until the decision, Ryuzi shows 'No commands match' for them, and none of this is claimed.
  - Process note: early in this round, a .NET file call with a relative path resolved against the main checkout instead of this worktree. It rewrote the main checkout's `src/adapters/input/tui/composer.rs` with identical bytes. Afterwards, `git diff --quiet` in the main checkout exits 0, and its status shows only its earlier untracked `src/adapters/input/tui/menu.rs`. Nothing else there was touched, and every later write used an absolute path inside this worktree.
  - Unverified, in addition to the list above:
    - the fixed argument rows after a completed name (queued for C03);
    - the hidden built-ins (proposed decision);
    - the classic renderer's repaint after a frame that overflowed (later P03 classic cycle, ticket 64);
    - Tab and Enter on an alias that is also a user or project command's name (unit test only);
    - Enter with the menu open on a name typed in capitals, which runs the selected command by the selection rule (unit test only);
    - wrapped notices with wide characters, and wrapped no-match rows in the classic renderer at sizes other than 80x24 (unit tests only);
    - what the comparator does to secret-like text in 'Args from unknown skill' and to very long names (read from the reference module, not measured).
- 2026-12-07, workflow under owner delegation: verified delivery of the eight recorded entries on `p04/w7-p04-slash-menu-and-mentions` at `07f35175e3dd757cd38bfe8dcbdb7c90508ceb52`, whose code is `30ba02d49c8208c08de8bbbfeff9c33a1cfc3b6d` (`07f3517` changes only records). The Parity, Standards and Spec checks of this workflow passed: Parity matched all eight entries (evidence `4ebadf88-287f-44c6-a52c-27f9a901fb59`), and Standards and Spec approved with minor findings only. This is not integration.
  - Delivery: both boxes are now checked.
    - Compared at S2, with the profile effects at S4, in both renderers, and matched: filtering, Tab with the argument hint, aliases, and Enter on /exit, /quit and /tui with its argument; Esc keeping the draft, the cursor and focus; the no-match row and unknown commands; and `--disable-slash-commands`, where no menu opens, so no selection can run a command.
    - The negative paths were compared with them. The conditions that were not tested are listed under Unverified.
    - The masked rows the first comment named are not part of that claim and stay with their own entries:
      - skill, plugin and MCP rows (Ryuzi ships none; skill commands are P29, ticket 43);
      - agent rows, and agent mentions with absolute paths (M6);
      - submitted-mention payloads (M2);
      - running listed commands other than /exit and /tui (each command's own entry).

      The fixed argument rows after a completed name are narrowed out as well (see Notes for the owner). This replaces the first comment's reason for leaving the boxes unchecked.
  - Commits. The branch starts at `main` `b04ea3c70b40baa9b8b2def7db4ab76cf3b28c4b`, which is unchanged.
    - First round, recorded at `bfb500f00b133df55940de692c16f11ae30c0848`:
      - `46f10e1ff12b7b4a6ff0e3f97519f4e711b703b2` (clearance);
      - `21c69f4375b4e75da231ff4ef90b1282494c3c0b` (failing tests);
      - `ea057392c4466399748e239c9cf86420ee79247f` (implementation);
      - `63e3890855d73532cc8b8be621f4c4ebdede9b70` (the @ list's breadth-row test, written after the implementation);
      - `0b465e995a9b5aa8f61136c96dcc1e0c003c3f08` (failing tests) and `381e36786d7e84b89965b02afdb850519d34fb66` (fix);
      - `966f612a6a5eda1fab7256a6d88c2b5700b92dc2` (failing test) and `2fa6c37b61325b5b5d954aa6da104dc2f7ca0e96` (fix).
    - First fix round, recorded at `a772993e04c89108a7ef2c6c08bad000ee0ba084`:
      - `5766e72390ef6ff7b46e596142d9d1cf336c8a3d` (refactor);
      - `73b2d2bb2d95d08196967972b90b50219028492b` (failing tests) and `c9258d9800dce8ab78870bd18c60ac8a55f72914` (fix);
      - `44b8636db0ccf03258548044f0232a3bfa189002` (failing tests) and `65cea02621fd7776308b190a34d587f7d1a4efdc` (fix);
      - `9be2720bb4d6b4643d70aee7da816b4f613136b8` (failing test) and `294469d71f83b8bcbc4decce9094e174d867e496` (fix).
    - Second fix round, recorded at `07f35175e3dd757cd38bfe8dcbdb7c90508ceb52`:
      - `8179f07818e85d73418447d67d8095a73d27b868` (refactor);
      - `283076001f99da138e962872130c09cb5c62ea8e` (failing tests) and `30ba02d49c8208c08de8bbbfeff9c33a1cfc3b6d` (fix).
    - The git note on `ea05739` carries the verified result. The commit that adds this comment records the delivery.
  - Test first, reproduced by the Standards review in temporary detached worktrees:
    - At `21c69f4`, 7 of 7 discovery tests fail on what they check (a required wait that never matched, or a mismatched row such as 'bare @: row 15'), not on harness errors. The eighth, the breadth-row test, came in `63e3890`.
    - `0b465e9` has 4 failures and passes at `381e367`; `966f612` has 1 and passes at `2fa6c37`; `73b2d2b` has 11 and passes at `c9258d9`; `44b8636` has 2 and passes at `65cea02`; `9be2720` has 1 and passes at `294469d`.
    - At `2830760`, the round's 9 new unit tests fail. `an_alias_that_names_another_command_completes_the_entrys_own_name` already passes there; it guards a rule read from the reference, not measured. `hard_wrapping_drops_the_space_after_a_full_row` came in `30ba02d`. It replaces a test of the same round whose expectation the long80 capture in `72a1d676` contradicted, and Standards judged that it would fail against that round's one-row stub.
    - All of them pass at `07f3517`.
  - Checks at `07f3517`, re-run independently by the Parity, Standards and Spec checks, each with a scrubbed environment, `RYUZI_TEST_ROOT`, TEMP and TMP under the probe root, and the refusing proxy at the node's assigned loopback port:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`: clean (Standards).
    - `cargo test --locked`: passed in all three checks, with 164 unit tests, cli_root 23, cli_version 1, print 25 (1 ignored) and terminal_shell 1 (11 ignored).
    - `cargo test --locked --test terminal_discovery -- --ignored --test-threads=1`, under the serial lock: 8 of 8 in each check. Parity took 122 s; Standards held the lock from 22:05:16 to 22:08:44 (117 s of tests); Spec from 22:03:13 to 22:05:11.
    - The implementer's run at `30ba02d` passed all 44 ignored tests under the serial lock (21:49:02 to 21:57:37): terminal_discovery 8, terminal_exit 5, terminal_composer 8, terminal_shell 11, terminal_help 11, and the live print lane against the local Ollama server 1. The outputs are in evidence `d857c358-632c-476b-b7df-53086169d931`.
    - `Cargo.toml` and `tools/` are unchanged from `main`. Standards found no `unwrap`, `expect` or `panic` in non-test code, and no user or host name, home path, key, raw capture or reference asset in the diff.
    - Spec: the eight clearance files match the eight entries and carry the fields of `P01.json` plus `clearedBy`; every cited evidence, read, test and source path exists; every `testName` exists in `tests/terminal_discovery.rs`; and the five evidence folders the clearances cite exist.
  - Parity, evidence `4ebadf88-287f-44c6-a52c-27f9a901fb59`, an independent check of `07f3517` (code `30ba02d`), separate from the implementer's differentials `86d3c667`, `c3e1fd9c`, `53c4d5d6`, `72a1d676` and `d857c358`:
    - Setup: 90 comparator and Ryuzi pairs over 57 cases, each pair with the same argv, input and size; fresh run directories; a scrubbed environment; the refusing loopback logger at the node's assigned port as proxy. Runs named `ns1` turned the comparator's bundled skills off.
    - The command menu (`P04.json`): menu120 and menu80 (runs 1, 2 and ns1), ov120, ov80x5 and ov80x8 have no differing step. The Down walks and the '/he' list are the same in both programs (143 and 126 entry renderings equal). The only masks are the fixtures' own: header, skill rows and offset, column, footer.
    - Filtering and aliases:
      - fz120, fzcl120, case120 and case2x120 (runs 1 and 2), exit120 and quitsel2 have no differing step. case2x120 adds capital-letter notices with suggestions, and '/EXIT' with the menu open, which exits 0 in both programs.
      - Tab drafts: atab120 25 of 26, atab2x120 25 of 27 (26 of 27 in ns1), atab2cl120 26 of 27, atab3x120 47 of 49 (48 of 49 in ns1), atabuser120 7 of 7. In every differing draft the comparator completed a bundled skill (/doctor, /batch).
      - hint120: 80 of 81 hint rows (/effort narrowed) and 19 of 19 alias drafts.
      - desc120, a new case, walked 10 description-word filters with Down. The non-skill order is the same in all 10. In '/sess' and '/conv' (run 1), skill rows end the comparator's ten-step walk sooner, and the rows after them keep the same order. In '/cont', the comparator's first window shows 4 rows against Ryuzi's 5, because its fifth entry is the /doctor skill, whose description takes two rows; its walk then reaches /autocompact and /subtask, as Ryuzi's does. This also explains the remaining atab3x120 ns1 '/cont' difference, so it is not a ranking difference.
      - skillfree: 166 of 169 steps with skill rows show the same non-skill rows and selection. The other 3 are /agents (narrowed) and a column cut.
      - The /help panel and /clear steps in status120 are narrowed: Enter on a command Ryuzi does not run yet leaves '/name' in the draft.
    - Dismissal and negative paths:
      - No differing step in nm120, mid120, mid2120, near120, dup120, slash120, slashcl120, hist120, unavail120, long80 and long120 (runs 1 and 2), wide80 (wide characters in notices wider than the screen wrap the same) and dismiss120 (runs 1 and 2, under the serial lock).
      - long2x80 and long2x100 have no differing step with the release build. The debug build drew long filter text 475-780 ms after it was written, so their e3 and e4 steps were captured before it appeared.
      - nr120 differs only from '/a' → /add-dir onward: the dialog is narrowed, and the harness ended the comparator (exit 49374). extra120 differs only on /upgrade (narrowed).
    - User and project commands: menu120 with user and project commands seeded, including a name clash, dup120 and atabuser120 (user commands reset, quit and bg; all 7 Tab drafts equal) have no differing step. Ryuzi's profile held the seeded `commands/` files unchanged.
    - The @ list: mention80 (runs 1 and 2), kinds120, breadth120 and filemention120 have no differing step after the fixtures' agent-row (M6) and tied-file masks. The workspace trees are equal in every pair.
    - The @ list in git: kindsgit120, gitcommits120 and gitnocommit120 have no differing step. gitsub2120 and gitwt2120 differ only in the '@sec' absolute config-file rows and in where the bare '@' list places `.ryuzi\` against `.claude\`; both are narrowed (identity).
    - The classic renderer:
      - classic120 and classic80 (runs 1, 2 and ns1): the walks are equal in ns1, and in run 1 up to where skills shift them. Every differing window differs only in its indicator row. Each indicator was counted against the program's own list: 78 of 78 steps agree for both programs in ns1, and for Ryuzi in every run. With skills, the comparator's list is longer than its walk, so its indicators could not be checked.
      - classicat120 and classicat80 have no differing step.
      - longcl80, longcl120 and long2cl80 (release run 1) differ only in the narrowed classic redraw after a frame shrinks (ticket 64, ADR 0030), the description column and the resume hint (M3). Their no-match steps are equal.
    - Session-file status, observed and not compared (ADR 0015), evidence `4ebadf88`:
      - Ryuzi created no `sessions/` folder in any of the 90 runs. Its profile held only the seed and, where a draft was submitted or cleared, `history.jsonl`.
      - The comparator's rewrites, timed from the input to the change its watcher saw, in runs 1 and 2 under the serial lock (each includes the harness's start-up): /help Enter to 'waiting' 53-54 ms; Esc to 'idle' 88-91 ms; /clear Enter to 'idle' 34-39 ms; exit to removed 26-29 ms; a prompt's Enter to 'busy' (submit120) 113-120 ms; the first Ctrl+C to 'idle' 39-43 ms.
    - Effects:
      - The workspace trees were equal in 90 of 90 pairs, and the comparator's TEMP stayed empty.
      - Ryuzi's history matched in 83 of 90 pairs. The other 7 are narrowed: /agents, /add-dir, the /help panel and /clear in status120, and prompt submission in submit120.
      - Ryuzi made no network request. The comparator made 90 update checks and 24 refused POST /v1/messages calls with a dummy key, and git made 6 refused CONNECTs to github.com; all of them went to the loopback logger.
    - Timing, observed and not compared (evidence `4ebadf88`): the echo of long filter text took 24-38 ms in Ryuzi's release build, 8-14 ms in the comparator and 475-780 ms in Ryuzi's debug build.
    - Hygiene: the comparator's SHA-256 was `22c67de30d21ccd540329b9c81d045f023338be79ebfbce700be8656bae44a9a` before the first probe and after the last. The 41 Credential Manager target names did not change. Two home-path occurrences in the evidence's scripts were replaced with `<home>`, and the final scan for the account name, host name and home path found nothing. No repository file was edited.
  - Reviews: Standards and Spec both checked `07f3517` and approved, with four minor findings each; none blocks. Neither ran a comparator probe, so neither has an evidence ID of its own. Each finding is listed below under Unverified or Notes for the owner.
  - Unverified, in addition to the lists in the comments above:
    - a hand-typed '/HELP ': since `30ba02d` a typed name finds a command only in its own case, and `Composer::hint()` uses the same lookup, so it now shows no '[command]' hint, where it showed one before. Neither program was measured (Spec);
    - the first @ query in a large workspace: the index is built on the UI thread from `git ls-files --recurse-submodules` or a walk of up to 100,000 files, then cached for the session, so files created later do not appear. The comparator's timing and refresh were not checked (Standards);
    - platforms other than Windows: `src/adapters/output/files.rs` looks only for `git.exe` and always writes '\' in relative paths, and its unit test `a_subfolder_sees_git_paths_relative_to_it` uses a Windows path without `cfg(windows)` (Standards);
    - wrapped notices with wide characters in the classic renderer or at sizes other than 80x24 (wide80 compared the fullscreen renderer at 80x24 only);
    - narrowed in the parity check and not claimed: the auto-mode notice after /tui classic, /tui's tips, the '@sec' absolute config-file rows, and the place of `.ryuzi\` against `.claude\` in the bare '@' list.
  - Notes for the owner:
    - Record corrections, not made here because this step records only the delivery:
      - /color's choice list (Spec). `P04-filter-and-aliases.json` narrows it out as session state (M3), and the second fix round queues it for C03 with the other argument rows. Neither reason holds for /color: `fixtures/discovery/argument-commands.json`, which the entry cites, already characterizes the list. Tab on '/col' lists the nine choices with nothing selected, Down walks them and wraps (ten presses), Up wraps to 'default', and Tab inserts 'default' without a space. Only applying the color is session state. Ryuzi shows the '[red|blue|...]' hint with rows 31-35 blank. Either implement the list (and likely /tui's, a command Ryuzi already runs), or record a reason that holds and drop the C03 queue claim for /color.
      - `P04-classic-renderer.json` claims the wrapped no-match row with its blank rows and the classic notices' wrap, but its `tests` and `source` lists leave out `src/adapters/input/tui/wrap.rs`, which `P04-dismissal-and-negative-paths.json` lists (Spec). The auto-mode notice in `classic-renderer-120x40.json` (rows 7-11), which puts 110 cells on its first row and drops the space after that full row, also supports the wrap rule and could be cited.
      - The C03 queue items of the three comments above and the classic redraw item for the later P03 classic cycle exist only in this ticket; ticket 03 and ticket 64 have nothing for them (Spec). P03 set the precedent in `58363bf`, adding a 'Queued by P03' item to ticket 02. The Integrate phase should carry them over.
    - Integration hazard: the main checkout still has the untracked, empty `src/adapters/input/tui/menu.rs` (0 bytes). This branch adds that file, so the merge will refuse until it is removed (Standards; see also the first fix round).
    - Code (Standards, minor):
      - `src/domain/fuzzy.rs` re-implements Fuse.js's bitap search and scoring: distance 100, the 0.001 floor, an EPSILON for an exact match, the 1/sqrt(tokens) field norm rounded to three decimals, and a product of grade^(weight × norm). Its module docs cite only 'the comparator's matcher'. Fuse.js is Apache-2.0, CONTRIBUTING.md requires keeping third-party notices, and the workflow forbids transliterating the minified bundle. Record where the algorithm came from: a THIRD_PARTY_NOTICES entry if it was adapted from Fuse.js source, or a note that it is an independent reimplementation of the measured ranking, so that the owner can confirm it is not a port of the bundled code.
      - Terminal presentation in the domain layer: `Catalog::column()` computes a cell column (4 + the longest '/name' + 3), `Command::shown_description()` adds the ' (user)' and ' (project)' suffixes, and `src/domain/mention.rs` parses the draft's @ token at the cursor. AGENTS.md and the plans/001 layout keep terminal rendering in adapters; the column could move next to `column_at` in `tui/menu.rs` and the label formatting into the composer.
      - The synchronous @ index and the Windows-only assumptions in `files.rs` are listed under Unverified above.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-08, integration under owner delegation: `w7/tip` (`be34837`), which carries `p04/w7-p04-slash-menu-and-mentions` (`3c7360c`) and the [wave 7 report](../waves/w7.md), was merged into `main` with `--no-ff` as `219958a52c8e7c2fbb5ae152d305de3462b49396`, without conflict; its tree equals `w7/tip`'s. On that commit the root crate passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, and `cargo test --locked --no-fail-fast -- --ignored --test-threads=1` passes all 63 ignored tests, the pseudo-console lanes and the live S6 print lane; the three tools pass fmt, Clippy with `-D warnings` and their tests; and all 277 fixtures and 99 clearances parse. The [wave 7 report](../waves/w7.md#integration-and-gates) records the counts. Before the merge the untracked, empty `src/adapters/input/tui/menu.rs` was moved out of the main checkout, as the notes above asked; it was not deleted.
  - Integrated, delivered and verified: the eight recorded entries, as the Integrated line names them, at S2 with their profile effects at S4. Evidence: the parity check `4ebadf88-287f-44c6-a52c-27f9a901fb59` at `07f3517` (all eight matched), and the implementer's differentials `86d3c667-25d8-4a77-8be6-a7c8105f2cb4`, `53c4d5d6-7b7c-4025-890e-19ceada82ab2`, `72a1d676-6f4f-438c-959e-441df441dbe5`, `c3e1fd9c-be4a-4b61-b9fa-56776d12bb29` and `d857c358-632c-476b-b7df-53086169d931`.
  - Not compared: C03's wave 7 fixtures, now on `main` (menu and @ list keys and contributed commands at 120x40 and 80x24, the menu and @ list at 70x24, 60x20 and 40x20, the @ list in git at 80x24, the classic renderer's panels, and the run-directory dependence of agent rows). Whether M1 needs them is D29 (Open decisions in the delivery map), and M1 stays In progress until it is settled (wave 7 report, finding 4). The merged tree was not compared either (finding 5): P03's and P06's merges touched the same TUI files.
  - Network (wave 7 report, finding 3): the comparator runs of this ticket's git cases (`86d3c667-…`, `53c4d5d6-…`, `72a1d676-…`, `c3e1fd9c-…`, `4ebadf88-…`) put git on `PATH` with no `GIT_SSH_COMMAND` stub, so whether the marketplace install's SSH attempts left the machine is unverified. Whether to treat that as a breach of the network rule is an owner action in the wave 7 report.
  - Carried over, as the Spec review asked: the three "Queued for C03" lists above are now a Measurement item in [ticket 03](03-characterize-command-and-mention-discovery.md), and the classic redraw after a frame shrinks joins the P03 classic item of [ticket 64](64-close-the-release-scope-against-evidence.md).
  - Accepted with the integration and left for P04's next cycle (wave 7 report, finding 10, and the notes above): /color's choice list is narrowed with reasons the fixtures do not support; `P04-classic-renderer.json`'s lists leave out `src/adapters/input/tui/wrap.rs`; `src/domain/fuzzy.rs` follows Fuse.js's scoring with no provenance note, and the repository has no third-party notices file (an owner confirmation in the delivery map); the first @ query reads the workspace index on the UI thread; and `Catalog::column()`, `Command::shown_description()` and `src/domain/mention.rs` put terminal presentation in the domain layer. The hidden built-in commands, the hosted-service wording and the /color list are D35.
  - Still unverified: the items in the Unverified lists above.
- 2026-12-08, owner rulings under delegation:
  - [ADR 0032](../../../docs/adr/0032-close-p04s-m1-scope-in-the-default-renderer.md) settles D29. P04's M1 scope is its eight entries and C03's wave 7 default-renderer fixtures: menu keys, @ list keys and contributed commands at 120x40 and 80x24, the menu and @ list at 70x24, 60x20 and 40x20, the @ list in git at 80x24, and the run-directory dependence of agent rows. The classic panels move to a later P04 cycle tracked under [P50](64-close-the-release-scope-against-evidence.md). M1 stays In progress until a P04 cycle clears this scope and is integrated.
  - [ADR 0038](../../../docs/adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md) settles D35. The hidden built-ins stay hidden exactly as in the comparator. Hosted-service commands, `/upgrade` among them, give `/<name> is not available in Ryuzi.` (ADR 0022), and descriptions follow ADR 0003 and ADR 0022. `/color` lists the nine recorded choices: `P04-filter-and-aliases.json`'s narrowing of that list is reverted for P04's next cycle.
  - Confirmation (finding 10): `src/domain/fuzzy.rs` now carries a provenance note, and the new [THIRD_PARTY_NOTICES.md](../../../THIRD_PARTY_NOTICES.md) lists Fuse.js (Apache-2.0) under "Behavior matched". No Fuse.js code was used or adapted: the comparator's bundled matcher, which P04 read statically, holds no Fuse.js source or notice, only a Fuse-like interface (a `fuse` property, a `threshold` and weighted `keys`), and its search differs from Fuse.js's published one in the window narrowing and the bit order. `fuzzy.rs` does follow that bundled matcher step for step (the window narrowing, the bit order of the error rows and the scoring loop). Whether to keep it or rewrite it from the measured ranking is an owner question in the [delivery map](../../../plans/README.md).
- 2026-12-08, workflow under owner delegation, wave 8: the four entries on `p04/w8-p04-m1-scope-layering` at `28c0aae6b9974dd3311207d9b45b88888fc9894e`. This is not integration.
  - Entries:
    - ADR 0032 (D29): C03's wave 7 default-renderer fixtures (menu keys, @ list keys and contributed commands at 120x40 and 80x24; the menu and @ list at 70x24, 60x20 and 40x20; the @ list in git at 80x24 behind the git egress guard; the run-directory forms of `agent-mentions-120x40.json` and `agent-and-resource-mentions-120x40.json`). The @ list now merges files with the user's and the project's agents by score, from an index that also holds the command and agent files Ryuzi reads and the folders above them; agent rows share a label column, and Tab or Enter inserts `@"name (agent)" `.
    - ADR 0038 (D35): the hidden built-ins are listed only for their exact name, /upgrade never; /feedback, /mobile, /radio and /upgrade print '/<name> is not available in Ryuzi.' (ADR 0022); /login and /logout name the Provider account; /color lists its nine choices and refuses others, reverting `P04-filter-and-aliases.json`'s narrowing.
    - Wave 7 finding 10: the description column and the origin suffix moved to `tui/menu.rs` and `tui/composer.rs`, and the @ token, completion text and rows to the new `tui/mentions.rs`; `src/domain/mention.rs` keeps the index, its ranking and the merge. The first '@' starts reading the index on a worker thread, and the composer makes its list again when it arrives (a 10 ms poll while the worker runs).
    - Wave 7 finding 5: one parity run on the integrated tree for P03's and P04's default-renderer entries and P06's model label in the header.
  - Commits:
    - `89c9c363ec197d63145c68332b45497d908d506a` (clearances: `P04-default-renderer-fixtures.json`, `P04-hidden-and-hosted-commands.json`, `P04-presentation-layering.json`, `P04-integrated-tree-parity.json`, and `P04-filter-and-aliases.json`'s /color narrowing withdrawn);
    - `edff21832f71dd169bfbb9fef3bc02214ff5e251` (failing tests);
    - `28c0aae6b9974dd3311207d9b45b88888fc9894e` (implementation).

    The branch starts at `4b83143`, which merges `main` `36a5cc9` into the wave 7 branch.
  - Test first, at `edff218` against the code before `28c0aae`, in `tests/terminal_discovery.rs` under the serial lock:
    - (corrected in the fix round below: four failed, and the keys test failed only on its own draft clear) five of the seven new pseudo-console tests failed: `the_menu_and_mention_keys_in_the_default_renderer` ('mention keys 120x40 n: row 31'), `contributed_commands_in_the_default_renderer`, `agent_rows_in_the_mention_list` ('bare @: row 31'), `an_agent_mention_label_in_the_draft` ('@probe-ag') and `hidden_hosted_and_color_commands`;
    - `the_menu_and_mention_list_at_narrow_sizes` and `the_mention_list_in_git_at_80x24` passed: those frames were already right;
    - the composer unit test `the_first_query_does_not_wait_for_the_index` failed.

    `28c0aae` also corrected the new tests: two draft clears deleted one character too few (`c8` in the mention keys, `color cleared`), and form B built its paths with '/'. (Its commit message says three draft clears; the diff changes these two.) It also changed the expected descriptions of /feedback, /login, /logout, /mobile and /radio in the tests' `BUILT_INS` table to ADR 0038's wording. Those five expectations were therefore not written before the code; the commit message names only the draft clears and the separators.
  - Checks at `28c0aae`:
    - `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass. That run has 270 unit tests, 4 auth tests, 23 root tests, 1 version test, 27 print tests and 1 shell test; the pseudo-console tests are ignored.
    - Under the serial lock, `cargo test --locked --test <suite> -- --ignored --test-threads=1` passes all 70 ignored tests: terminal_discovery 15, terminal_default_renderer 6, terminal_model 5, terminal_composer 8, terminal_exit 6, terminal_help 11, terminal_shell 11, terminal_access 7, and the live print test against the local Ollama server on 127.0.0.1 (evidence `d2fc18b4-b306-4b01-b194-82a794632bf3`, `ignored/`).
    - The test root and temporary folder were under this run's probe root, outside the account's home directory.
    - `tools/` is unchanged from `4b83143`.
  - Differential, evidence `d2fc18b4-b306-4b01-b194-82a794632bf3`, at `28c0aae` (debug build, as `cargo test` builds it):
    - Setup: comparator and Ryuzi pairs with the same argv, keys and size; fresh run directories under the probe root, outside the account's home directory, with `HOME`, `USERPROFILE`, `TEMP`, `TMP` and the profile folder inside; a scrubbed environment; seeded onboarding and trust; `NO_COLOR`; this node's refusing logger on 127.0.0.1:19270 as proxy and base URL; the git egress guard (`GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0`, `GIT_SSH_COMMAND` at a logging stub that exits 255) in every run with git on `PATH`. Timed cases held the serial lock.
    - Compared, after the ADR 0001 and ADR 0005 substitutions: every row below the header, the drawn cursor, the walk orders, and the windows by selected entry. Masks are reported and never counted as matches: bundled-skill rows and the offsets they cause, built-in agent rows (M6), model-dependent rows (ADR 0018, including the comparator's first-launch auto-mode notice), descriptions that wrap differently after 'Claude Code' becomes 'Ryuzi', the resume line (M3), and the cases below.
    - ADR 0032's fixtures (w8 cases):
      - keys120 and keys80: the @ list keys (launch 3) match in 128 steps, with 1 masked agent step. The menu keys (launch 2) differ only at t7-t9 and s3-s4. Those are Enter on /theme, which opens the comparator's picker, and the mid-draft '/sim', which completes the bundled /simplify skill. Both are narrowed in `P04-default-renderer-fixtures.json`.
      - contrib120 and contrib80 differ only at c9: /probe-dup's row shows the skill's description (narrowed). The menu walk without the bundled skills has the same order: 87 comparator entries and 71 Ryuzi entries.
      - narrow70x24, narrow60x20 and narrow40x20 differ only at n9, where Tab inserts the entry the walk selected and the skill rows had shifted the walk. Without the skills, the walk orders are the same: 80 comparator entries and 63 Ryuzi entries.
      - Window rule: in every walk, each window both programs drew is the one Ryuzi's window rule gives for that program's own entry heights. That holds for 91 of 91 steps per contributed walk and 79 of 79 per narrow walk.
      - At 40 columns the comparator's two label rows move its path row to row 4. Ryuzi has no label row (ADR 0018) and draws the same path on row 3, which is compared there.
      - gitc80 (the git egress guard): no differing step. The stub's log was never created.
      - agentsA (form A) and agentsB (form B), launches 2 and 3: no differing step. In the @agent whole list (w2b), the order without agent rows differs. Scoring each program's drawn paths with Ryuzi's ranking, both orders never rise. The cause is the folder name: '.claude\agents\shared-agent.md' scores 109 for 'agent', because 'claude' holds an 'a', while '.ryuzi\agents\shared-agent.md' scores 129. With the six built-in agents among the comparator's 15 entries, the first drops out of the list and the second stays.
      - agentres: no differing step (17 and 31 steps). MCP resource rows are narrowed, and no MCP server ran.
    - ADR 0038 (hidden120): 59 steps match and 61 are masked; none differ.
      - The hidden names are listed only when typed exactly: '/agents', '/AGENTS', '/heapdump', '/pro-trial-expired', '/workflow-launch-exec', '/__remote-workflow' and '/sandbox' each list their command first, and '/agent' does not list /agents.
      - '/', '/log', '/feedback', '/mobile' and '/radio' show ADR 0038's descriptions.
      - '/upgrade' and '/extra-usage' match nothing in the menu. After Enter, the comparator's '/upgrade needs a Claude subscription…' stands where Ryuzi prints '/upgrade is not available in Ryuzi.'; this is deliberate (ADR 0038) and masked in 42 steps. '/extra-usage' is an unknown command in both programs.
      - Tab on '/col' lists the nine choices with nothing selected. Down walks them and wraps, Up steps back, and Tab inserts '/color default'. '/color mauve' gives the same refusal in both programs.
    - Wave 7 finding 10, frames unchanged: the P04 regression cases of earlier waves were rerun.
      - menu120, menu80, dismiss120, unavail120, filemention120, gitcommits120, case120, near120 and dup120 have no differing step. mention80 also has none; its three window differences are the tied files of `src\app\`, the same three as in evidence `d857c358`.
      - long80 has no differing step with the release build of `28c0aae` against both comparator runs. With the debug build, step b (75 characters typed after '/') was captured before Ryuzi drew it (timings below).
      - gitsub120 run 1: with git on `PATH` and only the subfolder trusted, the comparator opened its composer while Ryuzi showed the repository trust dialog. This is P02's rule, which `trust-git-subfolder-and-home.json` characterized with git off `PATH`. It is reported for P02 below and not classified here. Later runs trust the repository root too.
      - gitsub120 with run directories of the same form (kq3 and kq4) differs only at '@sec'. The comparator's `.claude\` folders hold the query's 'c', while Ryuzi's `.ryuzi\` folders do not, so they are not offered. The remaining rows keep their order under Ryuzi's ranking. This is the '@sec' identity narrowing already recorded in evidence `4ebadf88`.
    - Wave 7 finding 5, the integrated tree:
      - P03: escpairs (runs 1 and 2, 81 steps each), escpick, keysedit, firstrow, edit120, edit80, limits120, exitctrld, exitdraft, exitslash, overflow120, overflow80, cjkshort, cjklong, emoshort, spacelong, n70x24, n60x20, n40x20 and n30x20 have no differing step.
        - Two masks are new with the integrated tree. First, since P06, Enter 100 ms after Esc submits the draft, and with no Active Model Ryuzi answers 'No model selected · Run /model to choose one' (M2).
        - Second, a settle race in three Ctrl+C steps (timings below).
        - The comparator's description column at '/' comes from its bundled skills.
      - P06's model label: modelflag, modelproject and modeluser compare every row, including header rows 1-3 from column 11. Each has 4 matching steps and 6 masked ones (the mode footer, and the detailed view's further keys), with none differing. Header row 2 reads 'claude-haiku-4-5 · API Usage Billing' where the comparator reads 'Haiku 4.5 · API Usage Billing' (P06's mapping).
      - P04: the cases above.
    - Effects:
      - Only the comparator connected to the logger: 53 refused `CONNECT downloads.claude.ai:443` and 15 refused `POST /v1/messages` with the dummy key, the latter from escpairs' submits. No Ryuzi process and no git process connected.
      - The comparator's SHA-256 was `22c67de30d21ccd540329b9c81d045f023338be79ebfbce700be8656bae44a9a` before the first probe and after the last of every batch.
      - The 41 Credential Manager target names did not change.
  - Timing, observed and not compared (ADR 0015), evidence `d2fc18b4`:
    - long80 step b, from writing the text to the first draw of the no-match row:
      - comparator: 11-12 ms (n=2);
      - Ryuzi 28c0aae debug: 454-503 ms (n=7); 4b83143 debug: 386-400 ms (n=3);
      - 28c0aae release: 24-29 ms (n=3), plus 28 ms in one more run; 4b83143 release: 20-22 ms (n=6).
      - In a traced release run, 28c0aae handled the 76 inputs within 47 ms and drew once.

      So the debug build crosses the harness's 400 ms settle, where 4b83143's debug build sat at its edge. Evidence `4ebadf88` saw the same in long2x80 (475-780 ms in debug).
    - Settle race: after the Ctrl+C step's key, Ryuzi removes 'esc again to clear' 400-414 ms later and the Ctrl-C hint 803-815 ms later; the comparator removes its hint 810-813 ms later. These come from this run's escpairs runs 1 and 2 and P03's evidence `4e4f3d0e`. Ryuzi's snapshot comes after its last removal (1207-1220 ms), and the comparator's before its own (482-806 ms).
  - Unverified:
    - Enter on the six hidden commands; they are queued for C03, as `P04-hidden-and-hosted-commands.json` says;
    - Tab or Enter with no /color choice selected, and typing after '/color ';
    - bundled-skill, built-in agent and MCP resource rows;
    - the comparator's first @ query in a large workspace, and its index refresh after files change; Ryuzi keeps the index for the session;
    - profile folders named with '/' separators: every run here used '\' paths;
    - platforms other than Windows.
  - For C03: the mention-keys fixtures' notes say a folder suggestion is inserted with no space after it, but their own drawn cursor shows one space (column 11 for '@alpine\', column 8 for '@src\'). Enter on the six hidden commands has not been measured.
  - For P02: with git on `PATH` the comparator accepts a repository subfolder's own trust record (gitsub120 run 1, evidence `d2fc18b4`, `runs/reg/gitsub120/comparator-1`). Its profile afterwards held `projects` entries for the subfolder (trusted) and the repository root (not trusted). `trust-git-subfolder-and-home.json` measured repositories with git off `PATH` only, and Ryuzi follows it.
  - Hygiene: during the timing work, an instrumentation edit meant for an exported copy of the tree was written by a relative path into the main checkout's `src/adapters/input/tui.rs`, between 12:32 and 12:36. Nothing there was built, run or committed from it. It was reverted exactly, and the main checkout's `git status` was clean afterwards.
- 2026-12-08, workflow under owner delegation, wave 8 fix round: the standards and spec reviews of `c6234aa`, on `p04/w8-p04-m1-scope-layering`. This is not integration.
  - Commits:
    - `018598541e3deaa491c141e0590bfb52a047a5d8` (code and tests);
    - the commit that adds this comment (records: the clearances below and this ticket).
  - Standards review:
    - Blocking, the form A guard of `agent_rows_in_the_mention_list`. The old guard looked only at the probe root's own path, but the @ index matches the absolute paths of the agent files and of every folder above them, so a match can take letters from the root and from the folders and files below it together. The test now lists those paths for its agent files. It then requires the ones that hold each query's letters ('shared', 'no-desc', 'agent') to be exactly form A's, and for form B's 'no-desc', exactly the run directory and the folders and files below it. A root that breaks the form now fails at the guard with its own message, naming the paths, before anything launches.
      - A plain test, `the_form_guard_sees_letters_split_between_the_root_and_the_files`, checks the guard on the review's two roots. Under `...\root-head`, all six agent files hold 'shared'; under `...\r2`, only form A's three do.
      - Reproduced under the serial lock with `RYUZI_TEST_ROOT=D:\ryuzi-probes\p04w8fix\root-head` at `0185985`: the test fails at the guard ('form A: the absolute paths of the @ index that hold the letters of 'shared' in order are not the form's…'), listing the six files. It passes under the lanes' root (below).
      - Form A still depends on the test root, as the fixture's form A depends on its run directory. Under a root whose path supplies a query's letters, the lane fails at this guard and must be rerun under another root.
    - Correction of the wave 8 comment's test-first record, checked in evidence `62f1828e-5d45-4edd-b273-70d98f6e52e1` (`edff/`) under the serial lock:
      - At `edff218`, with its tests as committed, `the_menu_and_mention_keys_in_the_default_renderer` fails at 'mention keys 120x40 please: row 37'. That is the test's own `cleared("c8", 7)`, which `28c0aae` corrected, not 'n: row 31'.
      - With `28c0aae`'s `tests/terminal_discovery.rs` on `edff218`'s source, the keys test passes, and so do the narrow-size and git 80x24 tests. Four fail: agent rows ('bare @: row 31'), the agent label ('@probe-ag'), contributed commands ('contributed commands 120x40 bad: row 35') and hidden, hosted and /color (the `/agents` row is not listed).
      - So four of the seven new pseudo-console tests fail without the implementation, not five, and the keys test already held before `28c0aae`, as `edff218`'s commit message says. This agrees with the standards review's own reproduction.
    - `P04-filter-and-aliases.json`: the closing note now points to `P04-hidden-and-hosted-commands.json` and ADR 0038 for the hidden built-ins and for Enter on /feedback, /mobile and /radio, not only for /color.
    - Command and agent folders: one walk, `files::markdown_files`, replaces the copies in `commands.rs` and `agents.rs`. It follows linked folders, as the comparator's listing with ripgrep's `--files --hidden --follow --glob *.md` does (a static reading), but never into a folder it is already in. Before the change, a junction from `agents\sub\loop` back to `agents` made the agent walk read 64 copies of one agent (a temporary unit test at `0185985`'s parent, removed). The unit test `markdown_folders_follow_links_but_not_back_into_themselves` covers a loop and a link out.
    - The not-available notice for an alias is unchanged: it names the command, so '/ios' gives '/mobile is not available in Ryuzi.'. No measurement shows which name the comparator would use, so `P04-hidden-and-hosted-commands.json` records it as unverified.
    - Duplication: `Suggestion::Agent` holds an `Agent`, so its text is `Agent::label`. The TUI cuts agent descriptions with the domain's `mention::cut`, which no longer underflows for a room of 0. The pre-existing `cut` in `tui/menu.rs` was left as it is.
  - Spec review:
    - Blocking, entry 4 (wave 7 finding 5). Evidence `d2fc18b4` had left out P03's /tui no-ops and several other default-renderer entries. Evidence `62f1828e` adds them at `0185985`.
      - P03, 26 cases: tuipretty and tuicompact (the /tui no-ops, `tui-noops-120x40.json`), pt12, pt11, pt10, pt9 and pt8, edcode, edvim, ednano, edquoted, edhx, edemacs and edsubl, phedges, phhint, escwincc and escwinnew, conctrld and conkill, n20x12, n30x50 and n20x60, and spaceshort, emolong and comblong. None has a differing step under P03's own masks, and each has the step counts of P03's evidence `4e4f3d0e`. For n20x12 and n20x60 that means its second runs, since its first runs timed out. tuipretty and tuicompact no longer differ at 'enter' and 'later', where `4e4f3d0e` saw a plain space after '⎿' instead of the comparator's no-break space. History files are equal, and the console-mode reports of conctrld and conkill are equal.
      - '/tui fullscreen' in the fullscreen renderer leaves both programs' settings files byte-equal: rewritten with `"tui": "fullscreen"` from `{"theme": "auto"}` (tuipretty), unchanged when already set (tuicompact). That is the merge of P03's /tui with P07's settings writer.
      - P04, 27 default-renderer cases: tuisw120 ('/tui classic' typed and '/tui fullscreen' through the menu), status120, nm120, mid120, mid2120, extra120, slash120, kinds120, kindsgit120, breadth120, gitnocommit120, gitwt120, gitsub2120, gitwt2120, fz120, nr120, hist120, ov120, ov80x5, ov80x8, hint120, exit120, quitsel120, quitsel2, long120, atab120 and args120.
        - Each differs only at the steps that evidence `4ebadf88` classified as narrowed (`72a1d676` for quitsel120), or at fewer.
        - hint120 and args120 no longer differ at /color's choice rows (ADR 0038).
        - extra120's '/upgrade is not available in Ryuzi.' is ADR 0038's deliberate difference.
        - gitwt120 differs only where gitwt2120 does: the '@sec' config-file rows and the bare '@' place of `.ryuzi\` against `.claude\`, both identity narrowings.
        - quitsel120 is not evidence, as `72a1d676` found: its Down lands on a comparator skill row, so Enter runs the bundled /simplify, whose refused model request is the logger's 10 POSTs. quitsel2, which has no differing step, replaces it.
        - long120's step b differs only with the debug build, as long80's did. The release build of `0185985` has no differing step in three pairings.
      - `P04-integrated-tree-parity.json` now lists every case run, in both evidence IDs, and every P03 and P04 entry not run as a comparator pair on the integrated tree (see Unverified).
    - Superseded notes: `P04-dismissal-and-negative-paths.json` (/upgrade) and `P04.json` (the hosted wording) now point to ADR 0038 and `P04-hidden-and-hosted-commands.json`, as `P04-filter-and-aliases.json` does.
    - `P04-default-renderer-fixtures.json` records the agent folders above the Workspace in a git repository, their index paths, and the walk into linked folders as unverified. It also describes the new form A guard and lists `files.rs` and `tui/mentions.rs` among its tests.
    - `P04-integrated-tree-parity.json` cites `fixtures/terminal/model-origin-display.json`, not the missing `fixtures/selection/` path.
  - Checks at `0185985`:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes: 271 unit tests, 4 auth, 23 root, 1 version, 27 print (1 ignored), 1 discovery (the guard test) and 1 shell test; the pseudo-console tests are ignored there.
    - Every ignored lane passes, run one suite after another under the serial lock between 15:39:20 and 16:00:33 (evidence `62f1828e`, `ignored/`): `terminal_discovery` 15, `terminal_default_renderer` 6, `terminal_model` 5, `terminal_composer` 8, `terminal_exit` 6, `terminal_help` 11, `terminal_shell` 11 and `terminal_access` 7. `print`'s live test passes against the local Ollama server on 127.0.0.1:11434. That is all 70 ignored tests.
    - `RYUZI_TEST_ROOT`, `TEMP` and `TMP` were under `D:\ryuzi-probes\p04w8fix`, outside the account's home directory. `tools/` is unchanged.
  - Differential, evidence `62f1828e-5d45-4edd-b273-70d98f6e52e1`, at `0185985` (debug build, as `cargo test` builds it; release build only for long120's step b):
    - Setup, as in `d2fc18b4`:
      - comparator and Ryuzi pairs with the same argv, keys and size, and fresh run directories under `D:\ryuzi-probes\p04w8fix` with `HOME`, `USERPROFILE`, `TEMP`, `TMP` and the profile folder inside;
      - a scrubbed environment, seeded onboarding and trust, and `NO_COLOR`;
      - this node's refusing logger on 127.0.0.1:19271 as proxy and base URL;
      - the git egress guard in every run with git on `PATH`;
      - the timed P03 cases (the /tui no-ops, paste thresholds, editor names, queued keys and console modes) and the long120 timing runs held the serial lock.
    - Effects:
      - Only the comparator connected to the logger: 56 refused `CONNECT downloads.claude.ai:443` (2 of them in the smoke runs) and 10 refused `POST /v1/messages` with the dummy key (quitsel120). No Ryuzi process and no git process connected, and the ssh stub's log was never created.
      - The comparator's SHA-256 was `22c67de30d21ccd540329b9c81d045f023338be79ebfbce700be8656bae44a9a` before the first probe and after the last of every batch.
      - The 41 Credential Manager target names did not change.
  - Timing, observed and not compared (ADR 0015), evidence `62f1828e`: long120 step b, from writing 75 characters after '/' to the first draw of the no-match row. The comparator took 12-12 ms (n=2). `0185985` took 452-455 ms in debug (n=2, both after the snapshot) and 26-26 ms in release (n=2).
  - Unverified, in addition to the wave 8 list above:
    - for agents, the `.ryuzi/agents` folders above the Workspace in a git repository and their files' index paths; `agent-mentions-120x40.json` lists a git workspace as unverified;
    - command and agent folders reached through links: they are followed, except back into a folder the walk is in, from a static reading of the comparator's ripgrep flags;
    - the classic renderer's agent rows, /color choice list, hidden built-ins and cut long path rows. The composer is shared, so they reach the classic menu and @ list too, but none was compared there; ADR 0032 moves the classic panels to P50;
    - the names the comparator never lists (/vim, /design-consent, /usage-credits, /voice, /remote, /install-slack-app, /rate-limit-options, /limit-reset): typed in full they stay unknown commands;
    - the not-available notice after an alias of a hosted command ('/ios' and '/android' give '/mobile is not available in Ryuzi.');
    - comparator pairs on the integrated tree for P03's resize with a draft, forced termination, console modes around an interactive launch, the lone-Esc hold and Esc-key gaps other than 0 and 100 ms, and the exit paths under cmd.exe after 45 shell lines. Their keys ran directly in exitctrld, exitdraft and exitslash, and their /tui switches in tuisw120;
    - comparator pairs on the integrated tree for P04's cases of evidence `53c4d5d6` (mb120, ma120, md120, hints120 and the letters filters) and of `4ebadf88` (wide80, ov80x7, ov80x9, long2x80, long2x100, atabuser120 and submit120);
    - comparator pairs on the integrated tree for the classic renderer's entries (`P03-composer-classic.json`, `P04-classic-renderer.json`), left to later cycles by ADR 0030 and ADR 0032.

    On this tree, those entries are checked against their fixtures only by the ignored lanes.
  - Hygiene: while preparing the test-first check, two reads by a relative path resolved against the main checkout instead of this worktree. One read main's copy of a file this branch also has, and the other failed. Nothing was written there, and the main checkout's `git status` was clean at `36a5cc9` afterwards. Every later read and write used an absolute path. Evidence `62f1828e` leaves out the comparator's per-session `.key` files and the Credential Manager target lists.
- 2026-12-08, workflow under owner delegation, wave 8 parity fix round: the parity check of `029c260` (code `0185985`), evidence `c248d0ad-740f-4286-9035-b8d30907ff42`, on `p04/w8-p04-m1-scope-layering`. This is not integration.
  - Commits:
    - `4c748f654b0200e7d690ff0baf641bc4440812ee` (code and tests);
    - the commit that adds this comment (records: `P04-integrated-tree-parity.json`, `P04-mention-list.json` and this ticket).
  - Entry 4 (wave 7 finding 5) had three differences that no narrowing covered.
    - Fixed: '@READ' typed in one write while the @ list is open. The comparator lists the paths for the word after the last '@', though that '@' follows a path, and Ryuzi listed nothing. This showed in atopen2120 and, under that check's probe root, in gitwt120 and gitsub120 run 2.
      - The comparator reads a write's characters as one insertion. While its @ list is open, it goes on listing when no @ token starts at the start or after whitespace: for the path characters after the last '@', or else for the bare word before the cursor. An empty word, as after a bare '@', closes the list.
      - `4c748f6` does the same. `Console::typing` tells the shell when the next queued key is a character of the same read, and the composer then makes its list once, after the last of them, from the list open before the write. `mentions::continued` finds the word, and Tab and Enter replace it, keeping the '@' only when the word had one.
      - Test first: `an_at_word_typed_in_one_write_goes_on_listing_while_the_list_is_open` and `a_word_typed_in_one_write_after_a_space_lists_without_an_at_sign` failed before the change (no list where README.md is listed). `a_bare_at_sign_after_a_path_closes_the_list` passed before and after: it holds what atopen2120's o1b and o2a show. `a_continued_word_follows_the_last_at_sign_or_stands_alone` tests the word rule.
      - The bare word (a space and a word typed in one write while the list is open) follows a static reading of the comparator's word rule. It is not measured.
    - Narrowed, unverified: ov120 from u18-enter through zq-bs, row 0 only.
      - Once the transcript has scrolled so that the first notice's text row is the top row and its blank row is above the screen, the comparator leaves row 0 blank, and Ryuzi draws '∷ Unknown command: /nosuchthing1'. All 17 differing steps of `c248d0ad`'s two ov120 pairings differ at row 0 only.
      - The base build behaves like `0185985`, so this is older than this branch.
      - C03's evidence `c4253ed0-221d-446d-9ced-51bc61844dc9` (`captures/ov/launch-2`, F74 to F91) shows the comparator doing the same at 120x40 for the next notices. It still draws a partly scrolled header there, and `three-prompts-120x40.json` has a partly scrolled reply at row 0.
      - Which entries the comparator leaves out is not identified: one-row notices only, or any entry whose only visible row is its last. So the row is narrowed in `P04-integrated-tree-parity.json` and not changed.
    - Narrowed, unverified: tuisw120's `settings.json` key order after '/tui fullscreen' from the classic renderer.
      - The comparator writes `{"tui": "fullscreen", "theme": "auto"}` and Ryuzi `{"theme": "auto", "tui": "fullscreen"}`. After '/tui classic' alone (tuicl120), both write `{"theme": "auto", "tui": "default"}`, and P03's /tui no-ops are byte-equal.
      - A static reading of the comparator's settings writer suggests why: it rewrites the file from its schema-validated settings, whose keys follow the schema's order ('tui' before 'theme'), and appends new keys. Ryuzi keeps the file's order and appends.
      - That order belongs to the settings writer that P07 and C09 own and has no fixture, so it is narrowed in `P04-integrated-tree-parity.json`.
  - Contested: the check's `terminal_discovery` result, 14 of 15, failing `the_mention_list_in_git_workspaces` at 'subfolder @app: row 31'.
    - The check ran under a probe root of the form `...\parity-p04\t\p<pid>...`, whose letters supply 'a', 'p', 'p'. The check itself attributes the failure to the root, not to the product.
    - Under `RYUZI_TEST_ROOT=D:\ryuzi-probes\p04w8fix2\t`, which holds no 'a', the test passes at `4c748f6`, as it did at `0185985` under `D:\ryuzi-probes\p04w8fix` (evidence `62f1828e`).
    - Unlike form A of `agent_rows_in_the_mention_list`, this test has no root guard. A root that supplies a query's letters fails it at the list rows.
  - Checks at `4c748f6`:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes: 275 unit tests, 4 auth, 23 root, 1 version, 27 print (1 ignored), 1 discovery and 1 shell test.
    - Every ignored lane passes. They ran one suite after another under the serial lock between 18:33:05 and 18:54:07 (evidence `d5aed8e5-42e0-4808-a8f3-b8009c55515b`, `checks/timed/`): `terminal_discovery` 15, `terminal_default_renderer` 6, `terminal_model` 5, `terminal_composer` 8, `terminal_exit` 6, `terminal_help` 11, `terminal_shell` 11 and `terminal_access` 7. `print`'s live test passes against the local Ollama server on 127.0.0.1:11434. That is all 70 ignored tests.
    - `RYUZI_TEST_ROOT`, `TEMP` and `TMP` were under `D:\ryuzi-probes\p04w8fix2`, outside the account's home directory.
  - Differential, evidence `d5aed8e5-42e0-4808-a8f3-b8009c55515b`, at `4c748f6` (release build):
    - Setup, as in `c248d0ad`, with its driver copied and retargeted:
      - comparator and Ryuzi pairs with the same argv, keys and size, and fresh run directories under `D:\ryuzi-probes\p04w8fix2\reg`;
      - a scrubbed environment and `NO_COLOR`;
      - this node's refusing logger on 127.0.0.1:19271 as proxy and base URL;
      - the git egress guard in every run with git on `PATH`;
      - the serial lock held from the first lane to the last pair (18:33:05 to 19:04:17).
    - atopen2120 outside git and in git, atopen120 and attoken120 have no differing step. Both programs list README.md for '@src\app\@READ' and '@src@READ' ('/' in git), and nothing for '@src\app\@', for '@src\app\@READ' typed in one write, or for 'x@src'.
    - filemention120, breadth120, menu120, mention80 and kinds120 type text in one write. They have no differing step under the masks of `c248d0ad`'s compare script.
    - gitwt120 differs at 3 steps (at-d004, at-d005, sec) and gitsub120 run 2 at 1 step (sec). These are the identity narrowings already recorded for them: the bare '@' place of `.ryuzi\` against `.claude\`, and the '@sec' configuration-file rows.
      - Under this root, the comparator's draft before '@READ' does not depend on the root's letters. Both cases therefore match there without reaching the open-list path, and atopen2120 checks that path directly.
    - File effects are equal in all eleven pairs.
    - Effects:
      - Only the comparator connected to the logger: 11 refused `CONNECT downloads.claude.ai:443`. No Ryuzi, test or git process connected, and the ssh stub's log was never created.
      - The comparator's SHA-256 was `22c67de30d21ccd540329b9c81d045f023338be79ebfbce700be8656bae44a9a` before the first probe and after the last.
      - The 41 Credential Manager target names did not change.
      - Nothing needed redacting.
  - Unverified, in addition to the lists above:
    - the comparator's row 0 in a scrolled transcript whose top row is the last row of an entry (ov120 from u18-enter on);
    - the order of the keys in `settings.json` after the comparator rewrites it;
    - the bare word that the @ list goes on listing for after a space typed in the same write;
    - text typed in one write that the console delivers in more than one read. Ryuzi then makes the list after each read.
  - For C03: characterize the scrolled transcript's top row at several offsets and sizes, for one-row notices and for entries of several rows, to decide whether the comparator leaves out only one-row notices or any entry whose only visible row is its last.
  - For C09, and for P07, which owns the settings writer: characterize the order of the keys the comparator writes when it rewrites `settings.json`. Include known keys in non-schema order, unknown keys, and an invalid file.
- 2026-12-08, workflow under owner delegation, wave 8 second parity fix round. This round answers three checks of `be4a5c8` (code `4c748f6`) on `p04/w8-p04-m1-scope-layering`: the independent parity check, evidence `ce804774-6b60-4c80-8277-94b3ffea864b`, and the standards and spec reviews. This is not integration.
  - Commits:
    - `1707c8ba0967a2e2abc285be96bbe507718daddd` (tests, written first, and the git lane's root guard);
    - `748f9efc54f9fdbc1417140c1991849a257605cf` (code);
    - the commit that adds this comment (records: `P04-hidden-and-hosted-commands.json`, `P04-mention-list.json`, `P04-mention-list-in-git.json`, `P04-integrated-tree-parity.json`, `P04-presentation-layering.json` and this ticket).
  - Entry 2 (ADR 0038): `ce804774`'s new case spaces120 found two differences.
    - Fixed: the history line of a command typed with doubled spaces.
      - The comparator keeps the line as typed, '/color  mauve' and '/upgrade  now', while its transcript shows '❯ /color mauve'. Ryuzi wrote '/color mauve' and '/upgrade now', because `run()` rebuilt the line as '/{typed} {args}'.
      - Since `748f9ef`, the history keeps the draft as typed, trimmed at the ends, for every command typed with the menu closed. That is how it already kept an unknown name. Enter on a menu entry keeps '/name'.
      - The same rule now keeps '/radio  extra   spaces' as typed. That case is Ryuzi only: the comparator runs /radio, so there is nothing to compare.
    - Fixed: the comparator draws '∷ Args from /upgrade: now' under its /upgrade refusal, and Ryuzi had no such row.
      - Since `748f9ef`, a command the comparator never lists (`Listing::Never`, today only /upgrade) adds 'Args from /<typed>: <args>' after ADR 0038's line when it had arguments.
      - Reading of ADR 0038: its 'one result row' takes the place of the subscription refusal row, the only row that names the hosted service. The arguments row is the comparator's own and names no service, so it keeps the comparator's wording, as ADR 0022 keeps messages that do not depend on the service. The row was measured after ADR 0038 was accepted. If the owner reads 'one result row' literally, the row comes out again, and ADR 0038 must record that difference.
      - /feedback, /mobile and /radio give only ADR 0038's line: the comparator runs them, so it has no refusal to compare.
    - Still unverified: the notice after the aliases '/ios' and '/android' ('/mobile is not available in Ryuzi.').
  - Entry 4 and `P04-mention-list.json`: `ce804774`'s atword120 measured the bare word, which until then followed a static reading, and found no differing step. Both programs list README.md for '@src\app\ READ', '@src READ' and 'look at @src READ', each second part typed in one write while the list is open. This round's atword120 also has no differing step.
  - Standards review, blocking: `the_mention_list_in_git_workspaces` failed under any `RYUZI_TEST_ROOT` that supplies a query's letters, as `ce804774`'s '...\parity-p04\t' did for '@app'.
    - Since 28c0aae, the @ index holds the absolute paths of the command files and every folder above them. A query in the fixture that the root's letters can match therefore gets rows that the fixture does not hold.
    - Since `1707c8b`, the test checks the indexed configuration paths of the subfolder (READ, leaf, app, notes) and the worktree (app, READ) with `assert_form` before it launches. A bad root therefore fails at once, with the hint to choose another root. The fixture's expected rows are unchanged.
    - `matching()` now follows the index's smart case.
    - `the_git_guard_sees_a_root_that_supplies_a_querys_letters` checks the guard on the parity check's root form, without launching.
    - Under `RYUZI_TEST_ROOT=D:\ryuzi-probes\p04w8fix3\app\t`, the lane fails at the guard (evidence `996e850c-0765-4c3c-8962-b4d724b85e8f`, `checks/test-first/`). Under `D:\ryuzi-probes\p04w8fix3\t` it passes.
  - Standards review, minor:
    - Description column: `the_description_column_follows_the_listed_names_only` restores the two assertions that the move in 28c0aae dropped: 23 for the built-ins, and 28 with the project command frontend:forms:field. It adds a check that /workflow-launch-exec, listed by its exact name, leaves the column at 23.
    - `command.rs`'s module doc no longer claims the description column. It points to `menu::column`.
    - The @ list's label column, path shortening and description cut count terminal cells, with `view::grapheme_cells` and `view::cut`, as the rest of the view does (`748f9ef`). `rows_count_wide_characters_in_cells` covers them.
      - `src/domain/mention.rs`'s cut is private again.
      - No fixture has wide characters in the @ list, so those rows are unverified in both programs.
    - Process: `4c748f6` committed its tests with its code. The branch therefore does not show those tests failing on their own; the parity fix round's test-first record rests on a run against the code before it. This round commits the tests first (`1707c8b`) and the code after (`748f9ef`). Evidence `996e850c`'s `checks/test-first/` holds the runs at `1707c8b`:
      - `a_typed_command_keeps_its_line_in_the_history_as_typed` fails: history '/color mauve' where the test expects '/color  mauve'.
      - `rows_count_wide_characters_in_cells` fails: label column 14 where the test expects 20.
      - `hidden_hosted_and_color_commands` fails at 'two spaces after the name: row 28'.
      - `the_description_column_follows_the_listed_names_only` passes: it restores assertions that were already met.
      - `748f9ef` corrects one expectation of `rows_count_wide_characters_in_cells` that was wrong in `1707c8b`. Six CJK characters, not five, fill the 16 cells of the head. Its commit message says so.
  - Spec review:
    - `P04-mention-list.json`:
      - Its tests and source lists include `src/adapters/input/tui/mentions.rs`.
      - The word-rule amendment is dated 2026-12-08, and `clearedBy` names it.
      - It records `ce804774`'s atword120.
      - It lists as unverified a paste while the list is open, a write split across reads, and wide characters.
    - `P04-integrated-tree-parity.json`:
      - Its source list names `tui.rs`, `terminal.rs`, `composer.rs`, `mentions.rs` and `view.rs`.
      - Its conditions now allow a narrowed class: a difference that predates this branch or belongs to another ticket's entry. Such a class is recorded with its evidence, listed as unverified and queued here, as ov120's row 0 and tuisw120's key order are. An unclassified difference is still a failure, and a failure stops the entry.
    - `P04-mention-list-in-git.json` records the configuration-file paths that Ryuzi has indexed since 28c0aae, and the test's root guard.
    - `P04-presentation-layering.json` corrects 'pass unchanged': the column assertions were dropped, then restored in this round. It also records the cell count.
    - Entries 1 to 3 (ADR 0032, ADR 0038 and wave 7 finding 10):
      - They were last compared with the comparator at `0185985`, in evidence `c248d0ad`.
      - At `4c748f6`, they rested on the ignored lanes and on `d5aed8e5`'s pairs.
      - The independent check `ce804774` has since compared them at `be4a5c8` (code `4c748f6`).
      - This round compared entry 2's cases and the regression cases below at `748f9ef`.
  - Checks at `748f9ef`, evidence `996e850c-0765-4c3c-8962-b4d724b85e8f`:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes: 278 unit tests, 4 auth, 23 root and 1 version tests, 27 print tests (1 ignored), 2 discovery tests and 1 shell test.
    - Every ignored lane passes, one suite after another under the serial lock from 21:20:07 to 21:41:16 (`ignored/`). That is 70 tests:
      - `terminal_discovery` 15, `terminal_default_renderer` 6, `terminal_model` 5 and `terminal_composer` 8;
      - `terminal_exit` 6, `terminal_help` 11, `terminal_shell` 11 and `terminal_access` 7;
      - `print`'s live test, against the local Ollama server on 127.0.0.1:11434.
    - `RYUZI_TEST_ROOT`, `TEMP` and `TMP` were under `D:\ryuzi-probes\p04w8fix3`.
  - Differential, evidence `996e850c`, at `748f9ef` (release build):
    - Setup: parity-p04's driver and its strict compare and file-effects scripts from `ce804774`, retargeted.
      - The probe root was `D:\ryuzi-probes\p04w8fix3\reg`.
      - The refusing logger on 127.0.0.1:19271 served as proxy and base URL.
      - Every run with git on `PATH` had the git egress guard.
      - The serial lock was held from 21:42:36 to 21:57:26.
      - One case is new: spaces2120.
    - spaces120, runs 1 and 2, has no differing step, and history.jsonl is equal: '/color  mauve', '/hlp  me  now' and '/upgrade  now'. Both programs draw '∷ Args from /upgrade: now'. The only masked row is ADR 0038's line in place of the subscription refusal.
    - spaces2120 has no differing step. Both programs keep '/upgrade  a  b', '/color   mauve' and '/exit  now' in the history, and both draw '∷ Args from /upgrade: a  b'.
    - extra120, nm120, hist120, exit120, dup120, mention80, kinds120, breadth120, atword120 and atopen2120 have no differing step.
    - hidden120, unavail120, args120, tuisw120 and menu120 differ at the same steps and rows as `ce804774`'s strict reports. Once the comparator's random spinner word is normalized, 203, 18, 281, 599 and 8 rows compare with none differing. These are the classes recorded earlier:
      - Enter on /agents, queued for C03. hidden120's history, '/agents' against '/agents/agents', is the same class.
      - the bundled-skill windows and Tab targets;
      - tuisw120's settings key order, narrowed;
      - the exit rows.
    - File effects are equal in every other pair.
    - Effects:
      - Only the comparator connected to the logger, with 18 refused `CONNECT downloads.claude.ai:443`. No Ryuzi, test or git process connected, and the ssh stub's log was never created.
      - The comparator's SHA-256 was `22c67de30d21ccd540329b9c81d045f023338be79ebfbce700be8656bae44a9a` before the first probe and after the last.
      - The 41 Credential Manager target names did not change.
      - Nothing needed redacting.
  - Timing, observed and not compared (ADR 0015), evidence `996e850c`:
    - wall time per run: comparator 17-66 s (n=18), Ryuzi 4-52 s (n=18);
    - exit time from launch: comparator 2912-51176 ms, Ryuzi 2394-50413 ms.
  - Unverified, in addition to the lists above:
    - text pasted while the @ list is open. Ryuzi treats it as typed text, so the open-list word rule applies; neither program was measured;
    - text typed in one write that the console delivers in more than one read. Ryuzi then makes the list after each read;
    - the bare word after punctuation rather than a space;
    - wide characters in @ list rows;
    - secret-like arguments in the Args row. The comparator rewrites them, and shows '***' for a command marked sensitive (static reading); Ryuzi shows the arguments as typed;
    - the history line as typed for /tui, /login, /logout and /model typed with doubled spaces. /color, /upgrade, /exit and an unknown name are measured;
    - the notice after the aliases '/ios' and '/android'.
  - For C03: characterize the open @ list's word rule. The fixes rest on evidence `c248d0ad-740f-4286-9035-b8d30907ff42` (atopen2120), `d5aed8e5-42e0-4808-a8f3-b8009c55515b` and `ce804774-6b60-4c80-8277-94b3ffea864b` (atword120). Cover:
    - the list going on after an '@' that follows a path ('@src\app\@READ', '@src@READ'), and its closing after a bare '@';
    - a bare word after a space, and after punctuation, typed in one write while the list is open;
    - the same texts pasted while the list is open;
    - a write that the console delivers in more than one read.
  - For C03: characterize the 'Args from /<typed>: <args>' row:
    - under each refusal of a never-listed command;
    - for a hidden exact-name command typed with arguments;
    - with secret-like arguments, and for a command marked sensitive.
  - For C03: characterize the history line of a typed command with spaces inside and at the ends, for /tui, /login, /logout and /model, and after Tab completion.
