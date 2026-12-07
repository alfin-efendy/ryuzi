# P03: Edit a draft and leave the terminal clean

ID: P03

Status: ready-for-agent

Milestone: M1

Families: F02

Seams: S2, S4

Requires gates: D0

Predecessors: P02

Clearance: recorded

Integrated: ca04280312e0e9f245c0473e0000f9f914b0beb1 for the seven recorded entries, each under seeded onboarding: composer editing in the fullscreen and classic renderers at 120x40 and 80x24, resize with a draft, exit paths, forced termination and its leftovers, the lone-Esc hold and Esc-key pairs, and console modes around an interactive launch, with the rows Blocked by assigns to M2, M3, M4, P04 and ADR 0021 masked or narrowed. Those rows, the header-path, narrow-width and classic-header contracts (D27) and every other entry: pending.

Blocked by: none for the recorded entries, each under seeded onboarding: [composer editing in the fullscreen renderer](../clearances/P03.json), [composer editing in the classic renderer](../clearances/P03-composer-classic.json), [resize with a draft](../clearances/P03-resize-with-draft.json), [exit paths](../clearances/P03-exit-paths.json), [forced termination and its leftovers](../clearances/P03-forced-termination.json), [the lone-Esc hold and Esc-key pairs](../clearances/P03-lone-esc-and-meta-pairs.json) and [console modes around an interactive launch](../clearances/P03-console-modes-interactive.json); and, for the default renderer's M1 scope of [ADR 0030](../../../docs/adr/0030-close-p03s-m1-scope-in-the-default-renderer.md), each under seeded onboarding in the fullscreen renderer: [a path wider than the screen in the trust dialog and the header](../clearances/P03-header-path-overflow.json), [header paths with wide characters, spaces, emoji and combining characters](../clearances/P03-header-wide-and-emoji-paths.json), [narrow widths](../clearances/P03-narrow-widths.json), [console modes after Ctrl+D twice and a forced kill](../clearances/P03-console-modes-ctrld-and-kill.json), [the Esc pairs and the keys after Esc](../clearances/P03-esc-pairs-and-pickers.json), [the keys measured from P03's queue](../clearances/P03-queued-keys.json) and [the editor name, the paste threshold on short screens and the /tui no-ops](../clearances/P03-editor-paste-and-tui.json). The pickers of esc-in-pickers-120x40.json and meta-p's model picker wait for the tickets that draw them; the stash tip and the footer row the comparator leaves out on short screens are gaps those clearances name; the classic-only rows wait for the later cycle tracked under P50 (ADR 0030). Submit and the rows it produces wait for M2 ([ADR 0007](../../../docs/adr/0007-no-model-request-before-a-submitted-prompt.md)), as does a kill timed on a reply frame; the model-dependent composer rows wait for M2 and M4 ([ADR 0018](../../../docs/adr/0018-show-the-model-origin-with-the-active-model.md)); the resume hint waits for session transcripts (M3); the command menu rows wait for P04; resizing during onboarding waits for the fresh-profile onboarding entry of P02 ([ADR 0021](../../../docs/adr/0021-no-start-up-reachability-check.md)).

## Delivery

- [x] At two viewport sizes, paste wide and multiline text, edit it and exit. Check draft/cursor, classic vs fullscreen behavior and restored shell on normal and interrupted exits.
- [x] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P02](17-open-a-trusted-or-restricted-workspace.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-07, workflow under owner delegation: the seven recorded entries pass the 13 tests in `tests/terminal_composer.rs` and `tests/terminal_exit.rs` on `p03/w6-p03-composer-exit-esc-modes`. They cover:
  - composer editing in both renderers at 120x40 and 80x24, the 800/801-character paste limit and the timed hints;
  - resize with a draft under cmd.exe;
  - the exit paths, including the mode rewrite after 5 s idle and /tui in both directions;
  - forced termination with its strikes, fallback, pending-entry expiry and reused live process id, recorded in `.ryuzi.json`;
  - the lone-Esc hold in the composer, in the Ctrl+C window and in both dialogs, and the Esc-key pairs;
  - the console modes around an interactive launch.

  The tests run in the pseudo-console lane, which is ignored in the default run. The delivery boxes stay unchecked because some rows still wait, as Blocked by says: submit, the model-dependent rows, the command menu rows and a kill timed on a reply frame. This is not integration.
  - Commits: `37734e8b1933f466f5f26e3aa0ad0a051f5aa679` (clearance), `36b5a223dcfe313c34c66eefe9006ca9d60a93fd` (failing tests), `f3d5f2cb84bbeb57f2af036540b130db12811c7a` (implementation), `16b9f512d8aa75b4a133c0342d02e3a49e4f1507` (test seed), `6554900681c5f5425203fe4ce588a9227183b108` (failing tests for the two differences the differential found) and `ad6ea0805f26cbe4b138ff7c7fe48e64d8da2d91` (their fix). The branch starts at `main` `8c7c0a500c69e0b3faee5433f4d196570d45ecee`.
  - Test first: at `36b5a22` the pseudo-console tests failed against P02's composer, which had no editing, no classic renderer, no Esc hold, no Ctrl+D exit, no boot record, and crossterm's raw mode instead of input mode 0x0208. At `6554900` the two new composer unit tests failed against `f3d5f2c`: the paste hint came back once the exit window ended, and Ctrl+C erased 'esc again to clear'. Two test mistakes were corrected in `f3d5f2c`: the hint test read row 35 instead of 34, and the console-mode wrapper's first line followed the test harness's unterminated line.
  - P02 regression: `the_home_directory_asks_for_trust_each_session` compares `.ryuzi.json` byte for byte with its seed. A clean fullscreen session now records and clears its boot entry, which rewrites the file in serializer form, as the comparator rewrites its own state file. The test seed now writes the empty `projects` object as `{}` (`16b9f51`).
  - Checks at `ad6ea08`: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass. That run has 99 unit tests, 22 root tests, 1 version test, 15 print tests and 1 shell test; the pseudo-console tests are ignored. `cargo test --locked -- --ignored --test-threads=1` also passes all 34 ignored tests: the 13 new ones, P02's 10 shell tests, the 10 help tests, and the live print test against the local Ollama server on 127.0.0.1. The test root was under the probe root, outside the home directory. `tools/` is unchanged from `main`.
  - Differential, evidence `8d6ecffc-73de-4892-8cc7-83bfeff0ff26`. Both sides ran from fresh probe roots with a scrubbed environment, seeded onboarding, `NO_COLOR`, and a refusing loopback logger as proxy and base URL. The cases were:
    - editing in both renderers at both sizes;
    - the paste limit;
    - resize under cmd.exe;
    - the exit paths under cmd.exe;
    - two forced kills through the disabled launch;
    - seeded pending entries, both reused and expired;
    - the Esc cases in both renderers;
    - Esc in the trust dialog, in its Ctrl+C window and in the invalid settings dialog;
    - the console-mode wrapper at 80x24.
    - Compared, after the ADR 0001 substitutions:
      - draft rows, the cursor cell and the timed hints at every step;
      - exit codes and the modes left after exit (alternate screen, bracketed paste, mouse, keyboard stack, cursor);
      - the main-screen transcript, including the 45 shell lines kept;
      - the header path after each resize;
      - history entries, the `tui` setting and the backslash flag;
      - the boot record's shape: pending count and keys, strikes and the disabled entry;
      - the strike notices;
      - the console-mode sequences.
    - Run 1 (`f3d5f2c`) found two differences, both fixed in `ad6ea08`:
      - The comparator ends 'paste again to expand' as soon as the draft no longer holds the paste's placeholder. In the run, Ctrl+C cleared the draft.
      - The comparator's Ctrl+C leaves 'esc again to clear' up until the Esc window runs out. In run 2, with Ctrl+C 300-302 ms after Esc, the comparator erased the notice 856-858 ms after the Esc write, 802-803 ms after drawing it; Ryuzi at `ad6ea08` erased it 852-853 ms after the write (evidence `8d6ecffc`, step esc-then-ctrl-c). This holds in both renderers.
    - Runs 2 and 3 (`ad6ea08`) matched on every compared observation, apart from two comparator-side events the index records:
      - In run 2's forced-kill case, the comparator's killed process id was given to the next launch's cmd.exe. That launch therefore saw a live pending entry, which is the reused-pid rule. Runs 1 and 3 matched every launch.
      - In run 2's reused-pid case, the comparator restored the terminal at the second Ctrl+C, but its process outlived the 15 s wait.
    - The strike notices are the same single line after the substitution. The console wraps it at a different column because Ryuzi's name is shorter.
    - Timings, observed (evidence `8d6ecffc`):
      - First output after a lone Esc, held then drawn: comparator 52-60 ms, except 109 and 128 ms for run 2's classic Esc pair; Ryuzi 50-63 ms. This includes the dialogs and the second Esc of a pair.
      - 'Press Ctrl-C again to exit' erased after the key: comparator 810-811 ms, Ryuzi 803 ms.
      - Esc in the Ctrl+C window drew nothing; the hint went 810-814 ms (comparator) and 801-815 ms (Ryuzi) after Ctrl+C.
      - Esc then b gave meta-b at gaps of 0-1 ms and Esc then b at 101-109 ms on both.
    - Console modes, on both sides, exiting by Ctrl+C twice and by /exit: input 0x01F7, then 0x0208, then 0x0007, then 0x01F7; output 0x0007 throughout (runs 1 and 2).
    - The proxy logger saw no connection in runs 2 and 3. In run 1 it stopped at once on a stale stop file, so the port refused connections without logging them. The comparator hash was unchanged before the first and after the last probe, and the Credential Manager target names were unchanged.
  - Unverified:
    - Esc pair gaps between 43 and 52 ms, and Esc then b in the classic renderer at gaps other than those above.
    - The classic renderer's layout after /tui classic: the comparator's auto-mode paragraph is model-dependent and excluded.
    - `pastedContents` in history for a placeholder, and a second paste expanding a placeholder ('paste again to expand' is shown, not acted on).
    - Up on the draft's first row and history navigation.
    - The editor name when `VISUAL` or `EDITOR` is set; all runs showed Notepad.
    - Re-arming of the Esc window after Ctrl+C by a later Esc on a non-empty draft. This follows the comparator's static reading and was not run.
    - The comparator's console title 'claude' before a strike notice, which was not compared.
    - Every color, since all runs used `NO_COLOR`; Windows Terminal and other hosts.
    - Submit, the model-dependent rows, the command menu rows, a kill timed on a reply frame, and resizing during onboarding, which are out of scope.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, workflow under owner delegation: fix round after the P03 checks.
  - Parity, evidence `2d8c94ed-f4f8-445c-b4d5-cdec42111118`: every entry matched except one launch of the exit paths. After '/tui fullscreen' from the classic renderer and Ctrl+C twice, the comparator's main screen keeps the command echoed as '❯ /tui fullscreen' with an ordinary space, a spinner row and an emptied composer with its drawn cursor in column 2. Ryuzi left '❯' and a no-break space followed by '/tui fullscreen' in the composer, and `tests/terminal_exit.rs` asserted that form. The comparator relaunches itself here; Ryuzi switches in its own process, so before it enters the alternate screen it now redraws its classic frame as the relaunch leaves it:
    - the echo row, a blank row, the spinner row (blank in Ryuzi, not compared) and a blank row;
    - the emptied composer;
    - one blank row below the cursor.
    The rows and the cursor were read from the fixture's own evidence `325ce115-577a-4221-b1f8-1dc7e26da03f` (exit/e1 and e2, launch 6) and from `2d8c94ed`.
  - Commits: `ee68c9dabf5f76802dc28acc70cfff66d727bc04` (tests) and `ec44cdea3ae6e29ace677b5e1772b3adadc07ab1` (fix). Test first: with the new tests on `5937a36`, `exit_paths_under_cmd` failed with 8 rows after the shell lines instead of 12.
  - Replay, evidence `1b7fe099-4690-4274-8c4f-7d03c0c96a43`: Ryuzi at `ec44cde` ran the mismatching launch again from a fresh probe root, with the stored scenario and the profile the earlier launches left. Its final main screen matched the comparator capture stored in `2d8c94ed`:
    - every row, after trimming trailing spaces, except the masked header, spinner and footer rows;
    - the cursor at row 38, column 0, visible;
    - the inverse cell at row 35, column 2;
    - the modes after exit and exit code 0.
    The comparator was not run again. Its hash was unchanged before and after, the refusing logger on the node's assigned loopback port saw no connection, and the Credential Manager target names were unchanged.
  - Checks at `ec44cde`:
    - `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass: 100 unit tests, 22 root tests, 1 version test, 15 print tests and 1 shell test.
    - `cargo test --locked -- --ignored --test-threads=1` passes all 34 ignored tests, including the live print test against the local Ollama server on 127.0.0.1.
    - The test root and temp directories were under the probe root. `tools/` is unchanged from `main`.
  - Tests changed with it:
    - `exit_paths_under_cmd` and `forced_termination_strikes_and_fallback` assert the kept classic frame after '/tui fullscreen': rows, drawn cursor, cursor and the blank row below it.
    - The classic launch of `exit_paths_under_cmd` now waits 5.3 s before its command and checks the classic renderer's mode rewrite without mouse modes. Until now only the fullscreen rewrite was tested.
    - The Esc-hold check requires the other keys within 20 ms, as the clearance states; it allowed 45 ms.
    - The composer unit test no longer asserts that Backspace into a placeholder leaves '[Pasted text #2 +3 lines', which no fixture measures.
  - Clearances amended:
    - [P03](../clearances/P03.json): the paste hint ends when Ctrl+C clears the draft holding its placeholder, citing `8d6ecffc` launch l1 of the four editing cases. Backspace, Delete, Right and meta-f are named as not compared.
    - [P03-lone-esc-and-meta-pairs](../clearances/P03-lone-esc-and-meta-pairs.json): Esc then Ctrl+C keeps 'esc again to clear' until the Esc window ends, citing `8d6ecffc` run 2 with its observed times.
    - [P03-exit-paths](../clearances/P03-exit-paths.json): the kept classic frame and the classic mode rewrite.
    - [P03-forced-termination](../clearances/P03-forced-termination.json): the same kept frame, and the boot check under classic settings as not compared.
    - Missing source and test files were added to the lists: `Cargo.toml`, `Cargo.lock`, `src/domain.rs`, `src/adapters/output.rs`, `src/adapters/input/tui/view.rs` and `tests/common/json.rs`.
    - The C02 ticket queues a characterize item for each observation these clearances rely on outside a fixture.
  - Unverified, in addition to the list above:
    - Backspace, Delete (CSI 3~), Right and meta-f: Ryuzi implements them as plain editing keys, but no fixture or differential measured them. meta-f follows the comparator's static reading only.
    - Backspace or Delete at either end of a placeholder, and the paste hint after the placeholder leaves the draft by any way other than Ctrl+C.
    - The boot check when `settings.json` selects the classic renderer: Ryuzi records strikes and the disabled entry without a notice, following the static reading of the comparator's boot check, which was not run.
    - The kept classic frame when '/tui fullscreen' is submitted while the classic frame does not reach the screen's last row; both measured launches ran under 45 shell lines.
    - The Esc window after Esc then Ctrl+C, beyond its notice: whether a new draft's Esc in that window clears it.
  - Layout note: the input adapter writes history and the profile directly through the output adapters. That is unchanged here; an application-layer port may be needed once sessions land in M3.
- 2026-12-07, workflow under owner delegation: verified delivery of the seven recorded entries on `p03/w6-p03-composer-exit-esc-modes` at `58363bf17468f56484007a98f6b56cf5cbe53e0d`, whose code is `ec44cdea3ae6e29ace677b5e1772b3adadc07ab1` (`58363bf` changes only records). The Parity, Standards and Spec checks of this workflow passed: Parity matched all seven entries, and Standards and Spec approved with minor findings only. Both Delivery boxes are now checked: the two viewport sizes, typed wide text, multiline and long pastes, editing, both renderers, and the restored shell after clean exits and forced kills were compared at S2, with the profile effects at S4, and matched. The rows Blocked by assigns to later cycles are not part of that claim and stay pending: submit, its rows and a kill timed on a reply frame (M2, ADR 0007), the model-dependent composer rows (M2 and M4, ADR 0018), the resume hint (M3), the command menu rows (P04) and resizing during onboarding (ADR 0021). This replaces the first comment's reason for leaving the boxes unchecked.
  - Commits:
    - First round: `37734e8b1933f466f5f26e3aa0ad0a051f5aa679` (clearance), `36b5a223dcfe313c34c66eefe9006ca9d60a93fd` (failing tests), `f3d5f2cb84bbeb57f2af036540b130db12811c7a` (implementation), `16b9f512d8aa75b4a133c0342d02e3a49e4f1507` (test seed), `6554900681c5f5425203fe4ce588a9227183b108` (failing tests) and `ad6ea0805f26cbe4b138ff7c7fe48e64d8da2d91` (fix), recorded at `5937a368e6a2758b9511ee6f36aee1c0bfe95827`.
    - Fix round after the first parity check: `ee68c9dabf5f76802dc28acc70cfff66d727bc04` (failing tests) and `ec44cdea3ae6e29ace677b5e1772b3adadc07ab1` (fix), recorded at `58363bf17468f56484007a98f6b56cf5cbe53e0d`.
    - The git note on `f3d5f2c` carries the verified result. The commit that adds this comment records the delivery. The branch starts at `main` `8c7c0a500c69e0b3faee5433f4d196570d45ecee`, which is unchanged.
  - Test first, reproduced by the Standards review in temporary worktrees:
    - at `36b5a22`, with a stub of the boot-record logic, `lone_esc_hold_and_meta_pairs`, `console_modes_around_an_interactive_launch`, `exit_paths_under_cmd`, `forced_termination_strikes_and_fallback` and `seeded_pending_entries_by_age_host_and_process` fail;
    - at `6554900`, `the_paste_hint_ends_when_its_placeholder_leaves_the_draft` and `ctrl_c_leaves_the_esc_window_to_run_out` fail;
    - at `ee68c9d`, `exit_paths_under_cmd` and `forced_termination_strikes_and_fallback` fail with 8 rows after the shell lines instead of 12.
    - All pass at `58363bf`.
  - Checks at `58363bf`, re-run independently by the Parity, Standards and Spec checks with a scrubbed environment, TEMP, TMP and `RYUZI_TEST_ROOT` under the probe root and the refusing proxy at the node's assigned loopback port:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes 100 unit tests, 22 root tests, 1 version test, 15 print tests (1 ignored) and 1 shell test.
    - `cargo test --locked -- --ignored --test-threads=1` passes all 34 ignored tests, including the live print test against the local Ollama server (Parity). Standards ran the 13 P03 pseudo-console tests (`terminal_composer` 8 of 8, `terminal_exit` 5 of 5), and Spec re-ran `exit_paths_under_cmd` and `forced_termination_strikes_and_fallback`.
    - `tools/` is unchanged from `main`. All 7 P03 clearances parse, name only existing paths, and together list every file the branch changes.
  - Parity, evidence `e402eae5-7faa-49e1-af96-89e3fee54482`, with its own comparison and a driver copied from `2d8c94ed` plus one case, independent of the implementer's differential `8d6ecffc-73de-4892-8cc7-83bfeff0ff26` and replay `1b7fe099-4690-4274-8c4f-7d03c0c96a43`:
    - Ryuzi was a debug build of `58363bf`, with `conpty-capture` from the branch. Both programs ran the same 20 cases, 19 in scope and one beyond the clearances, with the same keys, sizes and timing.
    - Probe conditions: an environment built from scratch; fresh profile, home, temporary directory and workspace per program and case; the refusing loopback logger as proxy, which saw no connection.
    - Compared after the ADR 0001 substitutions and the clearances' ADR 0018 masks: each step's cell grid, drawn cursor, cursor, modes and exit status; the main transcript; and the effects on profile, temporary directory, home and workspace. The comparator-only `backups/` and `sessions/` are not compared (ADR 0015).
    - Composer editing in the fullscreen renderer: every step matched at 120x40 and 80x24 (edit 40 of 40, hints 62 of 62, and limits 11 of 11 at 120x40, where the fixture has the paste limit). Timed rows, sampled: the editor hint was gone 4946-5054 ms (comparator) and 4942-5052 ms (Ryuzi) after the first Ctrl+J, was not restarted by the second and went at once on Backspace; the paste hint was gone 7920-8027 and 7919-8023 ms after the paste, and when Ctrl+C cleared the draft holding its placeholder it ended and did not return on either side; the Ctrl-C hint was gone 782-893 ms after the key. `.ryuzi.json` held only the seed plus `hasUsedBackslashReturn: true`, no `history.jsonl` was written, the temporary directory held only `ryuzi/` and `settings.json` was unchanged.
    - Composer editing in the classic renderer: 0 differing steps out of 40, 62 and 11 at 120x40 and out of 40 and 62 at 80x24. Exit by Ctrl+C twice left the last frame with its inverse cell at (6,2), the cursor visible at (9,0), the modes restored with focus reporting still set, and exit 0 on both sides.
    - Resize with a draft under cmd.exe after 45 shell lines: 15 of 15 steps matched, with the header cut with '…' at 80 columns, the draft rewrapped to 76 cells and back, and each shell line kept exactly once.
    - Exit paths: the `2d8c94ed-f4f8-445c-b4d5-cdec42111118` mismatch is fixed. After '/tui fullscreen' from the classic renderer and Ctrl+C twice, both main screens held the header, the echo '❯ /tui fullscreen' with an ordinary space on row 30, the emptied composer on row 35 with its inverse cell at (35,2), and the visible cursor at (38,0) with row 39 blank. The Ctrl-C hint's erase arrived 810 ms (comparator) and 803 ms (Ryuzi) after the key. The mode rewrite matched: with mouse modes before a fullscreen Ctrl+D 5742 and 5727 ms after the previous key, none before a second Ctrl+D 367 and 368 ms later, and without mouse modes before the classic command after more than 5 s idle. Ctrl+D in a draft deleted forward without arming exit. `history.jsonl` got the three commands with the same keys, `settings.json` went to `default` and then `fullscreen`, and no boot keys were left after a clean exit.
    - Forced termination: every launch of the forced-kill, pending-entry and reused-pid cases matched: the modes left set and the 45 shell lines after a kill, the strike notices as logical lines after substitution (the console wraps them at another column because Ryuzi's name is shorter), the strikes, the classic fallback, the pending entries dropped or kept by age, host and process, and the boot record's shape in every launch, with the version and process ids as placeholders. The title differed only by identity.
    - Lone Esc and Esc-key pairs: 0 differing steps in both renderers and both dialogs. Esc's first effect came 52-59 ms (comparator) and 50-53 ms (Ryuzi) after the write, other keys' 1-9 and 0-2 ms. With Ctrl+C 366-370 ms after Esc, 'esc again to clear' was erased 855-856 ms (comparator) and 852-854 ms (Ryuzi) after the Esc write. One write or gaps of 0-32 ms gave meta-b, and gaps of 61-102 ms gave Escape then b, on both sides in both renderers. Esc in the trust dialog exited 0, also inside its Ctrl+C window, and in the invalid-settings dialog exited 1.
    - Console modes at 80x24 under a wrapper, exiting by Ctrl+C twice and by /exit: input 0x01F7, then 0x0208, then 0x0007, then 0x01F7, output 0x0007 throughout, and exit 0. The 0x0007 step was held 22.8-26.8 ms by the comparator and 1.4-3.3 ms by Ryuzi; this duration is not compared.
    - Narrowed-out rows that differed, none deciding the verdict: the /exit menu rows (P04), the tips rows 6-9 under the flicker-free notice, the spinner row of the kept classic frame (comparator '· Polishing…', Ryuzi blank), the comparator's resume hint (M3) after /tui classic and in the forced-kill run, the masked auto-mode paragraph after /tui classic, and the version, process ids and title by identity.
    - The extra case ran '/tui fullscreen' from a classic frame that does not reach the screen's last row: both sides drew the same frame, and apart from the spinner row and the comparator's resume hint, Ryuzi's cursor sat where the comparator's did before that hint. It is outside the clearances, so the C02 queue item stands.
    - Hygiene: the comparator hash was unchanged before the first and after the last probe, the Credential Manager target names were unchanged, and no marker file lay between the probe root and the drive root. The evidence's REDACTIONS.md records the host and home path redactions; no real-profile content was found.
  - Reviews: Standards approved with seven minor findings and Spec with four; none blocks. Each is listed under Unverified or Notes for the owner.
  - Unverified, in addition to the lists above:
    - the editor name when `VISUAL` or `EDITOR` holds a quoted path with spaces, such as `"C:\Program Files\Microsoft VS Code\bin\code.cmd" --wait`: Ryuzi takes the first whitespace-separated token and would show 'Program' (Standards);
    - control characters in a short paste in the classic renderer: the composer turns only CR into LF, and the classic renderer writes tabs and escape sequences to the console as they are, which would move the real cursor and throw off the wrap and later rewrites; the fullscreen renderer drops them (Standards);
    - a `settings.json` that is not a JSON object when /tui switches the renderer: Ryuzi drops the error and reports the switch, and the comparator's behavior is not characterized (Standards);
    - the paste threshold on screens under 12 rows, which follows the fixture's static reading and only a unit test covers, and '/tui classic' in the classic renderer or '/tui fullscreen' in the fullscreen one, which Ryuzi treats as no-ops (Spec).
  - Notes for the owner:
    - Record corrections, not made here because this step records only the delivery:
      - `P03-exit-paths.json` and `exit_paths_under_cmd` rely on the classic mode rewrite before a launch's first key (no earlier input, 5.3 s after the composer's first frame). The clearance cites only `timedEffects.classicRenderer.modeRewrite`, measured for a late Ctrl+C after an earlier key. The comparator showed the first-key case in `2d8c94ed` (r1 exit-paths/cc/tui-fullscreen, 1 ms after the command write) and Ryuzi matched there, but neither the clearance nor the C02 queue item cites that observation (Spec).
      - The C02 queue item omits the editor name with `VISUAL` or `EDITOR` set, the paste threshold on short screens and the /tui no-ops; plans/interaction-contract.md treats key bindings as per-state measurements, so they should be characterized before M1 closes (Spec).
      - The header reads 'Seams: S2', while five of the seven clearances record S2, S4 for the profile effects they compare (Spec). The header comes from the product design, so its change is left to the owner.
    - Made here: the fix-round comment named the proxy by a fixed port; it now names the node's assigned port (Spec).
    - Code (Standards, minor):
      - Layout: the input adapter calls `domain::renderer::check` and writes `history.jsonl`, `settings.json` and the boot record in `.ryuzi.json` through the output adapters, with no application use case between them. plans/001-product-design.md says `src/adapters/input` must not edit persisted history directly; this is the prompt history, not Conversation History, and the layout note above records it. Track it before M3.
      - `Shell::run`, `Shell::switch`, `Boot::arm` and `Boot::end` in `src/adapters/input/tui.rs` discard I/O errors with `let _ =`.
      - `change_boot_record` in `src/adapters/output/profile.rs` wraps its closure in an `Option` and `expect`s the result, which `update_file`'s `FnOnce` makes unnecessary.
      - `csi()` in `src/adapters/input/tui/keys.rs` formats a String for every CSI sequence to detect a paste start, and `fn cells` and `fn rule` in `view.rs` have no blank line between them.
      - Outside this diff: `test_root()` in `tests/common/mod.rs` accepts a `RYUZI_TEST_ROOT` at a drive root, which the workflow rules require test helpers to refuse (also the implementer and Spec).
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, integration under owner delegation: `w6/tip` (`4815842`), which carries `p03/w6-p03-composer-exit-esc-modes` (`e1febb0`) and the [wave 6 report](../waves/w6.md), was merged into `main` with `--no-ff` as `ca04280312e0e9f245c0473e0000f9f914b0beb1`, without conflict; its tree equals `w6/tip`'s. On that commit the root crate passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, and `cargo test --locked -- --ignored --test-threads=1` passes the pseudo-console lanes and the live S6 print lane; both tools pass fmt, Clippy with `-D warnings` and their tests; and all 196 fixtures and 67 clearances parse. The [wave 6 report](../waves/w6.md#integration-and-gates) records the counts.
  - Integrated, delivered and verified: the seven recorded entries at S2 on conhost, with their profile effects, as the Integrated line names them. Evidence: the parity check `e402eae5-7faa-49e1-af96-89e3fee54482` (all seven matched over 20 cases); the first parity check `2d8c94ed-f4f8-445c-b4d5-cdec42111118`, whose one mismatch `ec44cde` fixed; the replay `1b7fe099-4690-4274-8c4f-7d03c0c96a43`; and the implementer's differential `8d6ecffc-73de-4892-8cc7-83bfeff0ff26`.
  - D27, listed under Open decisions in the [delivery map](../../../plans/README.md), decides which further P03 contracts M1 needs: the header-path, classic-header, wide-path and narrow-width fixtures, C02's wave 6 entries once committed, and the keys P03 implements without a fixture.
  - Accepted with the integration and left for a P03 or C02 follow-up (wave 6 report, finding 4): [P03-exit-paths.json](../clearances/P03-exit-paths.json) relies on the classic mode rewrite before a launch's first key, which only `2d8c94ed-…` observed and which neither the clearance nor ticket 02's queue cites; that queue omits the editor name with `VISUAL` or `EDITOR`, the paste threshold on screens under 12 rows and the `/tui` no-ops; the header's `Seams: S2` while five clearances record S2 and S4; the code notes of the preceding comment; and `tests/common::test_root` accepting a drive root.
  - Still unverified: the items in the preceding Unverified lists and the rows Blocked by assigns to later cycles.
- 2026-12-07, owner ruling under delegation: [ADR 0030](../../../docs/adr/0030-close-p03s-m1-scope-in-the-default-renderer.md) settles D27. The comparator's default renderer is fullscreen: [exit paths](../../../fixtures/terminal/exit-paths.json), [the second forced-kill strike](../../../fixtures/terminal/forced-kill-second-strike.json) and [the lone-Esc hold](../../../fixtures/terminal/lone-esc-hold-120x40.json) state it as a run condition. P03's M1 scope:
  - the seven recorded entries, integrated at `ca04280312e0e9f245c0473e0000f9f914b0beb1`;
  - [header-path-overflow](../../../fixtures/terminal/header-path-overflow.json), [header-wide-and-space-paths-120x40](../../../fixtures/terminal/header-wide-and-space-paths-120x40.json) and [composer-narrow-widths](../../../fixtures/terminal/composer-narrow-widths.json);
  - C02's wave 7 entries for the default renderer, once characterized: console modes with Ctrl+D and after a forced kill, the Esc pairs and Esc in pickers and dialogs, other keys after Esc, widths below 40 and emoji in header paths;
  - fixtures in the default renderer for the keys P03 implements without one: Backspace, Delete, Right, meta-f, Ctrl+Home and Up on a draft's first row, Backspace or Delete at either end of a placeholder, the paste hint ending other than by Ctrl+C, and a later Esc in the Esc window after Ctrl+C.

  Moved to a later P03 cycle tracked under [P50](64-close-the-release-scope-against-evidence.md): [classic-header-path](../../../fixtures/terminal/classic-header-path.json), C02's classic-renderer cases and the classic half of ticket 02's queued item. This includes the kept classic frame and the boot check under classic settings, on which `P03-exit-paths.json` and `P03-forced-termination.json` rely. They stay required for full parity. The other entries in the Unverified lists that ADR 0030 does not name stay in P03 for a later cycle. Examples are the editor name under `VISUAL` or `EDITOR`, colors, combining characters in header paths and an old pending entry with a reused live process ID.
  - Under [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md), a P03 cycle that clears the three fixtures may be cleared now. The C02 entries and key fixtures wait for wave 7's characterization. M1 stays In progress until this scope and P04 are integrated.
- 2026-12-08, workflow under owner delegation: P03's M1 scope in the default renderer ([ADR 0030](../../../docs/adr/0030-close-p03s-m1-scope-in-the-default-renderer.md)), wave 7, on `p03/w7-p03-default-renderer-m1-scope`.
  - Branch contents:
    - It carries C02's wave 7 characterization, merged at `04cb9ce752c5582ef8a570b0ac5891b272803f20`.
    - Beneath that is P04's branch, whose integration is pending, so P04's commits travel with this branch until the owner integrates P04.
    - `main` (`b04ea3c70b40baa9b8b2def7db4ab76cf3b28c4b`) is unchanged.
    - Classic-only entries stay with the later cycle tracked under P50 (ADR 0030).
  - Entries and their new clearances:
    - [header-path-overflow](../../../fixtures/terminal/header-path-overflow.json) in the default renderer: the trust dialog's wrap and the composer header's cut ([P03-header-path-overflow](../clearances/P03-header-path-overflow.json));
    - [header-wide-and-space-paths-120x40](../../../fixtures/terminal/header-wide-and-space-paths-120x40.json) with the emoji and combining-character paths ([P03-header-wide-and-emoji-paths](../clearances/P03-header-wide-and-emoji-paths.json));
    - [composer-narrow-widths](../../../fixtures/terminal/composer-narrow-widths.json) and widths below 40 ([P03-narrow-widths](../clearances/P03-narrow-widths.json));
    - console modes after Ctrl+D twice and after a forced kill ([P03-console-modes-ctrld-and-kill](../clearances/P03-console-modes-ctrld-and-kill.json));
    - the Esc pairs, the keys after Esc, and Esc in the dialogs and in the lists that exist ([P03-esc-pairs-and-pickers](../clearances/P03-esc-pairs-and-pickers.json));
    - composer-keys-queued, paste-placeholder-keys and esc-window-ctrlc ([P03-queued-keys](../clearances/P03-queued-keys.json));
    - the editor name under `VISUAL` or `EDITOR`, the paste threshold under 12 rows and the /tui no-ops ([P03-editor-paste-and-tui](../clearances/P03-editor-paste-and-tui.json));
    - record fixes: [P03-exit-paths](../clearances/P03-exit-paths.json) now cites the first-key classic mode rewrite.
  - Commits:
    - `a7fdbe4642efe8604823be834f710601ccfab936`: clearances and record fixes;
    - `0efc78d4748914635bc5a713bc9cbe865017363c`: failing tests;
    - `31dfd24cac0f8a93c9dd9a9c2703b9a3d37b1ab8`: implementation;
    - `72979a1e772daff4a254cb318ea5c92867113193`: a failing test from the differential;
    - `5afa756555afc4d81825576cb40b3ffa88d0f95a`: its fix.
  - Test first:
    - At `0efc78d`, 8 unit tests failed, and 5 of the 6 pseudo-console tests in `tests/terminal_default_renderer.rs` failed. `a_path_wider_than_the_screen_in_the_dialog_and_the_header` and `console_modes_after_ctrl_d_twice_and_a_forced_kill` passed at once, since the behavior was already there.
    - At `72979a1`, `the_no_op_result_follows_its_marker_with_a_space_and_a_no_break_space` failed: Ryuzi wrote two spaces after '⎿'.
    - Added in the fix round of 2026-12-08: the editor name was covered first by the pseudo-console test `editor_name_paste_threshold_and_tui_noops`, which the Standards review of `1fb0f38` found failing at `0efc78d` on `[("VISUAL","code")]: row 34`. The unit test `the_editor_is_named_by_the_table_or_its_base_name` came with the implementation, `31dfd24`.
  - Changes:
    - The header:
      - The text column is columns - 11 cells. The name and version wrap at spaces, and the label row stays blank (ADR 0018).
      - The path is cut to max(columns - 15, 20) cells by whole graphemes and broken by cells. A ZWJ sequence or a skin tone counts 2 cells; any other grapheme counts the sum of its code points.
      - The logo stands beside the middle rows.
    - Only a letter or digit, CR or DEL joins a held ESC.
    - Backspace and Delete take a placeholder whole. Home at a row's start goes to the row above. Meta-d and meta-Backspace delete a word, and meta-Enter inserts a line break.
    - Esc on a new draft in the Esc window after Ctrl+C is the second press.
    - Up on the first row and Down on the last walk this launch's history, with 'History n/N' in the upper rule.
    - The editor is named by the comparator's table or its base name.
    - /tui naming the running renderer prints the command and '  ⎿ ' with U+00A0 before 'Already using the … renderer.'. It does not rewrite a settings.json that already names that renderer.
  - Checks at `5afa756`, with TEMP, TMP and `RYUZI_TEST_ROOT` under the probe root:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes 174 unit tests, 23 root tests, 1 version test, 25 print tests (1 ignored) and 1 shell test.
    - `cargo test --locked --no-fail-fast -- --ignored --test-threads=1`: passes all 51 ignored tests, under the serial lock: the live print test against the local Ollama server and the pseudo-console tests (`terminal_composer` 8, `terminal_default_renderer` 6, `terminal_discovery` 8, `terminal_exit` 6, `terminal_help` 11, `terminal_shell` 11).
  - Differential, evidence `4e4f3d0e-81a2-4b98-afef-cd2d76cb2ef2`:
    - Setup:
      - Ryuzi ran as debug builds of `31dfd24` and `5afa756`; the comparator was the pinned `claude.exe`.
      - Both ran in the pseudo console, in 40 cases with the same keys, sizes and timing. Each run had its own profile, home, temporary directory and Workspace, and an environment built from scratch. The proxy was a refusing loopback logger, which saw only the comparator's requests.
    - Compared after the ADR 0001 substitutions and the ADR 0018 masks: the bottom frame exactly, the header by parts, the rows between them, the inverse cells and visible cursor, the exit status, history.jsonl, settings.json and the console-mode reports.
    - Result: every entry matched. With the masks named in the evidence's README, no step differs.
    - The /tui no-op row differed in the first batch and matched once `5afa756` was applied.
    - The console-mode reports were equal:
      - Ctrl+D twice: input 0x01F7 before and after, output 0x0007, exit 0;
      - kill: input 0x0208 left set, output 0x0007, exit 1.
    - Hygiene:
      - The comparator hash was unchanged before the first and after the last probe of each batch.
      - There were 41 Credential Manager target names before and 41 after, none added or removed.
      - The scan found the home path only in one batch log's driver traceback, which was redacted (REDACTIONS.md). No real-profile content was found.
  - Timings, observed, not compared (`4e4f3d0e`, escwincc and escwinnew):
    - First output after a lone Esc on a draft: comparator 54 ms, Ryuzi 62-63 ms.
    - The second Esc of escwinnew: comparator 58 ms, Ryuzi 62 ms.
    - The Esc window's end: comparator 855 ms after the Esc, Ryuzi 868 ms.
  - Gaps for the owner, masked in the differential:
    - Found by this run, outside the clearances' compared conditions:
      - At 20 columns the comparator wraps '  Press Ctrl-C again to exit' onto two rows, '  Press Ctrl-C' and '  again to exit', and its frame grows by one row. Ryuzi cuts it to '  Press Ctrl-C again'. The wrap width is not traced.
      - A second paste while 'paste again to expand' shows expands the placeholder into its lines and inserts nothing more in the comparator. Ryuzi inserts another placeholder.
    - Kept from the clearances:
      - the comparator's 'Tip: ctrl+s to stash' (Ryuzi has no stash);
      - the footer row the comparator leaves out on short screens (at 9 and 8 rows, and when inserted lines fill 11 or 12 rows);
      - how the console draws a split grapheme in a path;
      - the frame rows below a header of 61 combining sequences;
      - the list rows of later tickets;
      - the model picker on Esc then p, and Esc then Enter 100 ms later submitting a turn (M2);
      - the resume line after /tui (M3).
  - Proposed C02 queue items, for observations this run relies on outside a fixture:
    - the footer hints at widths where they wrap;
    - a second paste while the paste hint shows;
    - the rule that leaves out the footer row on short screens;
    - an editor command that names an IDE in the comparator's IDE table.
  - Unverified:
    - history from earlier launches and more than one entry;
    - an editor command that is exactly the key of an IDE the comparator knows;
    - the classic renderer's header, which now uses the same rule but is left to P50;
    - colors (all runs used `NO_COLOR`);
    - Windows Terminal and other hosts;
    - the cause of Ryuzi's later Esc draw.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-08, workflow under owner delegation: fix round after the Standards and Spec reviews of `1fb0f38`, on `p03/w7-p03-default-renderer-m1-scope`.
  - Commits:
    - `e91ec9925b0a21af546df0dfb9fd29762f77b647`: failing tests;
    - `9528dc32de5f486a5363497f447d20e1cb164c25`: implementation;
    - the commit that adds this comment: the clearance amendments, ticket 02's new queue item and this comment.
  - Test first, at `e91ec99`:
    - `header_paths_are_cut_by_grapheme_and_cell` failed. emo-short's path row had a zero-width joiner where the fixture's row has a space.
      - The assertion is again the strict one: the row as the pseudo console shows it, spaces, joiners and grapheme tails included.
      - `31dfd24` had relaxed it with `without_split_tails` when it added the narrowing for these rows. This round removed both.
    - `editor_name_paste_threshold_and_tui_noops` failed at 12 rows with three inserted lines. Ryuzi kept its footer row, so its frame sat one row higher than the comparator's.
    - The new unit test `a_frame_on_a_short_screen_leaves_out_its_footer_row` failed at 12 rows with three draft lines.
    - `meta_keys_delete_words_and_insert_a_newline` now expects the editor name that this process's `VISUAL` and `EDITOR` give, not 'Notepad'. The Standards review found that it failed whenever either variable was set. It passed at `e91ec99` and passes now with `VISUAL=code` and `EDITOR=vim` set (checks below).
  - Changes:
    - Joined emoji:
      - Conhost draws a sequence that holds a zero-width joiner in more cells than the two the frame gives it: the joiner takes a cell of its own, and each emoji after it takes two. Ratatui writes only the cells it changed, so that tail stayed on screen.
      - `src/adapters/input/tui/joined.rs` wraps the console backend of every terminal the shell opens: the fullscreen screen and the inline dialogs. Right after such a sequence it writes blank cells over the tail, then writes again what the frame shows in those cells.
      - Flags and skin-tone sequences have no joiner and get no blanks. emo-short's row, which holds a flag and ends in a skin-tone sequence, matches that way.
    - The fullscreen frame keeps its footer row only while the notice row, the two rules, the draft's rows and the footer row take at most half the screen, that is 2 × (draft rows + 4) ≤ rows. This fits every point that [paste-threshold-short-screens](../../../fixtures/terminal/paste-threshold-short-screens.json) measured. Elsewhere it is Ryuzi's own rule (unverified, queued in ticket 02).
    - Standards cleanups:
      - The history skips a draft equal to its last entry. The separate `kept` field is gone.
      - The paste placeholder is made and read from one definition in `draft.rs`.
      - The header tests no longer call `.to_vec()`.
  - Records:
    - Clearances amended, each with a dated note in `clearedBy` in the form of `P01-help-console-mode.json` and `P05-model-setting.json`:
      - [P03-header-wide-and-emoji-paths](../clearances/P03-header-wide-and-emoji-paths.json): the narrowing is withdrawn and the emo rows are compared exactly. The flag, skin-tone and classic cases are named as unverified, and the comb-long frame rows stay narrowed with evidence `4e4f3d0e`.
      - [P03-editor-paste-and-tui](../clearances/P03-editor-paste-and-tui.json):
        - the footer row on short screens is now compared;
        - the /tui result row's space and no-break space, as fixed in `5afa756`;
        - the second paste is named as a gap.
      - [P03-esc-pairs-and-pickers](../clearances/P03-esc-pairs-and-pickers.json): the joined keys are narrowed to the b, f, d and p measured. Other keys after Esc, and meta-d and meta-Backspace in the middle of a draft, are unverified.
      - [P03-queued-keys](../clearances/P03-queued-keys.json): Esc on a draft typed after Ctrl+D has armed exit is unverified.
      - [P03-lone-esc-and-meta-pairs](../clearances/P03-lone-esc-and-meta-pairs.json): its meta-key sentence points to the Esc-pairs clearance for the characters that join.
      - The earlier amendments now have their notes: [P03-exit-paths](../clearances/P03-exit-paths.json) (`58363bf`, `a7fdbe4`), and [P03-header-path-overflow](../clearances/P03-header-path-overflow.json) and [P03-narrow-widths](../clearances/P03-narrow-widths.json) (`0efc78d`).
    - Corrections to the comment above:
      - Its "Kept from the clearances: how the console draws a split grapheme in a path" was wrong. `31dfd24` added that narrowing itself, without an evidence ID and together with the relaxed assertion. Both are withdrawn, and the rows now match.
      - Its "Only a letter or digit, CR or DEL joins a held ESC" describes Ryuzi. The comparator was measured joining b, f, d, p, CR and DEL, and not joining a full stop, Esc or Left.
      - Its Test first list now has the editor-name note.
    - [Ticket 02](02-characterize-terminal-input-and-restoration.md) has a new queue item dated 2026-12-08. It lists the observations this scope relies on outside a fixture, following the ADR 0030 precedent.
  - Checks at `9528dc3`, with TEMP, TMP and `RYUZI_TEST_ROOT` under the probe root. The records commit changes no code.
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes 180 unit tests, 23 root tests, 1 version test, 25 print tests (1 ignored) and 1 shell test. It passes again with `VISUAL=code` and `EDITOR=vim` set.
    - `cargo test --locked --no-fail-fast -- --ignored --test-threads=1` passes all 51 ignored tests under the serial lock (02:38:14 to 02:53:44, +07:00):
      - the live print test against the local Ollama server;
      - the pseudo-console tests: `terminal_composer` 8, `terminal_default_renderer` 6, `terminal_discovery` 8, `terminal_exit` 6, `terminal_help` 11 and `terminal_shell` 11.
  - Replay, evidence `0361125f-0d5c-47d8-8a1d-aed08441c77b`:
    - Setup: Ryuzi, a debug build of `9528dc3`, ran in ten cases of the differential `4e4f3d0e`: emoshort, emolong, comblong, cjklong, pt8–pt12 and n20x12. It used `4e4f3d0e`'s driver, moved to a fresh root of the same length, so every Workspace path kept the length the comparator's run had.
    - Each run was compared with that evidence's stored comparator run. Two of `4e4f3d0e`'s masks were not applied: the path rows were compared exactly, and the footer row was not masked.
    - Result: 0 differing steps in every case.
      - emoshort shows 'ws-👩 é🇯 👍🏽' as the comparator does.
      - emolong ends in '…' with no laptop after it.
      - pt8–pt12 leave out the footer row where the comparator does.
      - Every case exited 0, and history.jsonl and settings.json were equal.
    - Hygiene:
      - The comparator's hash was unchanged before and after the batch; the comparator was not launched.
      - There were 41 Credential Manager target names before and 41 after.
      - The refusing logger on 127.0.0.1:19240 saw no request.
      - The scan found nothing to redact.
  - Gaps for the owner:
    - Not reported by the comment above (`4e4f3d0e`, escpick n=1, a Workspace with no files):
      - The comparator's @ list for 'look @' showed agent rows: 'claude (agent)', 'claude-code-guide (agent)', 'Explore (agent)', 'general-purpose (agent)' and 'Plan (agent)'.
      - Ryuzi opened no list. Its first Esc showed 'esc again to clear', its second cleared 'look @', and history.jsonl gained it. The comparator kept the draft.
      - This is for P04 and the agent tickets. The n=3 run, with a file in the Workspace, matched once the list rows were masked.
    - Still open, and queued in ticket 02:
      - at 20 columns, the comparator wraps '  Press Ctrl-C again to exit' onto two rows, where Ryuzi cuts it;
      - a second paste while 'paste again to expand' shows expands the placeholder in the comparator, where Ryuzi inserts another one.
    - Still open: the comparator's 'Tip: ctrl+s to stash'.
    - Closed by this round: two of the masks the comment above listed, the footer row the comparator leaves out on short screens and the split-grapheme path rows. Both now match without a mask (replay above).
  - For C02 or the owner, not changed here: C02's fixtures [header-emoji-and-combining-paths-120x40](../../../fixtures/terminal/header-emoji-and-combining-paths-120x40.json) and [widths-below-40](../../../fixtures/terminal/widths-below-40.json) name the probe path `D:\\ryuzi-probes\\c02w7\\{case}\\{run}\\`, a machine path in a committed fixture.
  - Unverified:
    - The classic renderer's effects of this scope, left to the later cycle tracked under [P50](64-close-the-release-scope-against-evidence.md) (ADR 0030):
      - the /tui classic no-op in the classic renderer;
      - the 'History n/N' label in the classic frame's rule;
      - the Esc pairs;
      - placeholder deletion;
      - history recall;
      - the header's grapheme cut and its wrap below 40 columns.
    - Esc on a draft typed after Ctrl+D on an empty draft has armed exit. Since `31dfd24` it shows the hint and then clears; before, Esc drew nothing while exit was armed.
    - The footer-row rule beyond the measured points: a draft of more than rows / 2 − 4 rows on a taller screen.
    - A joined emoji anywhere other than the two header path rows (a draft, the transcript, the trust dialog's path), and a flag or skin-tone sequence with text after it on the same row.
    - Keys after Esc that were not measured: other lowercase letters, capitals, digits and Tab; meta-d and meta-Backspace in the middle of a draft.
    - Still unverified from the comment above:
      - an editor command that is exactly a key of the comparator's IDE table;
      - history from earlier launches;
      - colors;
      - Windows Terminal and other hosts;
      - the cause of Ryuzi's later Esc draw.
  - Integrated: pending until the owner integrates the branch.
