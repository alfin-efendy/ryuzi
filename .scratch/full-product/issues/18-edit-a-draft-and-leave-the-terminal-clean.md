# P03: Edit a draft and leave the terminal clean

ID: P03

Status: ready-for-agent

Milestone: M1

Families: F02

Seams: S2

Requires gates: D0

Predecessors: P02

Clearance: recorded

Integrated: pending

Blocked by: none for the recorded entries, each under seeded onboarding: [composer editing in the fullscreen renderer](../clearances/P03.json), [composer editing in the classic renderer](../clearances/P03-composer-classic.json), [resize with a draft](../clearances/P03-resize-with-draft.json), [exit paths](../clearances/P03-exit-paths.json), [forced termination and its leftovers](../clearances/P03-forced-termination.json), [the lone-Esc hold and Esc-key pairs](../clearances/P03-lone-esc-and-meta-pairs.json) and [console modes around an interactive launch](../clearances/P03-console-modes-interactive.json). Submit and the rows it produces wait for M2 ([ADR 0007](../../../docs/adr/0007-no-model-request-before-a-submitted-prompt.md)), as does a kill timed on a reply frame; the model-dependent composer rows wait for M2 and M4 ([ADR 0018](../../../docs/adr/0018-show-the-model-origin-with-the-active-model.md)); the resume hint waits for session transcripts (M3); the command menu rows wait for P04; resizing during onboarding waits for the fresh-profile onboarding entry of P02 ([ADR 0021](../../../docs/adr/0021-no-start-up-reachability-check.md)).

## Delivery

- [ ] At two viewport sizes, paste wide and multiline text, edit it and exit. Check draft/cursor, classic vs fullscreen behavior and restored shell on normal and interrupted exits.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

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
    The comparator was not run again. Its hash was unchanged before and after, the refusing logger on 127.0.0.1:19160 saw no connection, and the Credential Manager target names were unchanged.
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
