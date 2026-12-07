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
      - The comparator's Ctrl+C leaves 'esc again to clear' up until the Esc window runs out, about 800 ms after the notice was drawn. This holds in both renderers.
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
