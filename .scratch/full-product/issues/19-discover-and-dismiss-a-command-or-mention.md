# P04: Discover and dismiss a command or mention

ID: P04

Status: ready-for-agent

Milestone: M1

Families: F02, F03

Seams: S2

Requires gates: D0

Predecessors: P03

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P03: Edit a draft and leave the terminal clean](18-edit-a-draft-and-leave-the-terminal-clean.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Filter and invoke a supported alias/argument; dismissal restores the draft and focus. An unavailable command cannot be invoked through a stale selection.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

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
