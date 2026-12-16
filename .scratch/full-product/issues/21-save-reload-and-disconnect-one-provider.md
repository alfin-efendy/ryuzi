# P07: Save, reload and disconnect one Provider

ID: P07

Status: ready-for-agent

Milestone: M2

Families: F04

Seams: S3, S6

Requires gates: D0, M1

Predecessors: P06

Clearance: recorded

Integrated: 219958a52c8e7c2fbb5ae152d305de3462b49396 for the seven cleared entries: an API key saved per Provider with current-user DPAPI, reloaded after a restart and reported by `auth status`; a DPAPI failure as an error; environment credentials never saved, after the approval prompt; the /login menu and its cancel; the saved Model across a relaunch, narrowed to the Model and the saved credential; disconnecting one Provider; and history kept after access loss. 0337d40c77f0315127c6b93f08745a56d4a18186 for wave 9's delivered entries: ADR 0035's bare logout of the active Provider (P07-bare-logout-active-provider); ADR 0035's owner edit for several connected Providers and none active, which disconnects nothing, lists the connected Providers and exits 1 from `auth logout` (P07-bare-logout-no-active-provider, without its proposed rules and wording); the regression parity of the seven integrated entries (P07-regression-parity); and the amended P07-dpapi-failure (wave 7 finding 9's citation) and P07-saved-model-relaunch. Pending: the proposed bare-logout rules for one connected Provider with none active and for none connected, the several-connected list's wording and an unreadable saved key (open decision D45); entry 7's effort half, the relaunch after `s` and Ultracode (not delivered; open decision D46); the S6 proof in a separate Windows profile; and every other entry.

Blocked by: [Milestone entry](../../../plans/README.md); [P06: Prove provider routing and consent offline](../../multi-provider-chat/issues/01-offline-provider-routing.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). P06 passed at bda50d0 and this branch builds on it; its integration is pending. Per entry: save, reload and `auth status` ([P07](../clearances/P07.json)), DPAPI failure ([P07-dpapi-failure](../clearances/P07-dpapi-failure.json)), environment key approval ([P07-environment-key-approval](../clearances/P07-environment-key-approval.json)), disconnect and `auth logout` ([P07-disconnect-one-provider](../clearances/P07-disconnect-one-provider.json)), the `/login` menu ([P07-login-menu-cancel](../clearances/P07-login-menu-cancel.json)), access loss ([P07-access-loss-keeps-history](../clearances/P07-access-loss-keeps-history.json)) and the saved Model at relaunch ([P07-saved-model-relaunch](../clearances/P07-saved-model-relaunch.json)) are cleared on their own contracts; the effort half of the relaunch and the relaunch after `s` still wait on the `/model` picker (P12), Ryuzi's effort levels and the per-Provider default and session-scope decision. Wave 9 (P07's cycle 2, on `p07/w9-p07-logout-effort-relaunch`, built on P06's wave 9 branch at `7ddb044`, where P06 passed its checks; its integration is pending): ADR 0035's bare logout ([P07-bare-logout-active-provider](../clearances/P07-bare-logout-active-provider.json)), its owner edit with the two proposed cases ([P07-bare-logout-no-active-provider](../clearances/P07-bare-logout-no-active-provider.json)) and the regression parity of the seven integrated entries ([P07-regression-parity](../clearances/P07-regression-parity.json)) are cleared on their own contracts. `/model`'s effort keys, `/effort`, the effort half of the relaunch and the relaunch after `s` are not cleared: they wait on the bare `/model` picker's entries for a Provider whose adapter lists no Models, on where a Model's effort levels and default effort come from (ADR 0001 and ADR 0034 rule out a table in Ryuzi), and on the per-Provider storage of effort and scope of a session-only choice, all proposed to Decide in this ticket's wave 9 comment.

## Delivery

- [ ] With a test secret in a disposable Windows profile, restart and inspect access status. DPAPI failure is an error; environment-only credentials are never saved. Removing one Provider leaves the other untouched.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [ ] Open for Decide (wave 9 fix round 1, 2026-12-12): rule on the bare logout cases [ADR 0035](../../../docs/adr/0035-log-out-of-the-active-provider-only.md) leaves open, as the merged `Chat::logout_active` now builds them: with no Provider connected the build's first Provider (Anthropic) is logged out; with one connected, that one; with no Active Model, the Provider that alone lists the configured Model, with or without access ([P07-bare-logout-no-active-provider.json](../clearances/P07-bare-logout-no-active-provider.json) and [P09-openai-adapter.json](../clearances/P09-openai-adapter.json), both restated).
- [ ] Raised by P14 (wave 10) from its parity check of `f91085f`, evidence `7621a1ab-e30c-4593-88f2-1d66b36df0a3` (`tests/ignored-*.log`): in `tests/terminal_access.rs`, `a_key_saved_at_login_and_the_saved_model_are_used_after_a_relaunch` and `a_key_that_cannot_be_saved_is_reported_whole` failed once each at the exit wait after Ctrl+C twice. The harness killed the process at 20 s and 24 s, with the machine at 91% CPU load, and an unchanged rerun at 20-60% load passed. Read from `ignored-nolock.log`:
  - The first test failed in its relaunch, which sends Ctrl+C after a fixed 1500 ms sleep following its prompt (`composer_steps`), not after the reply. The two presses were written 2406 ms and 2899 ms after Enter, so the prompt's Turn may still have been running.
  - In the second test the two presses were written 862 ms apart, more than the shell's 800 ms exit window (`EXIT_WINDOW` in `src/adapters/input/tui/composer.rs`). The second press then counts as a first one.

  Each test should wait for the state its exit keys depend on, and the exit should not rely on two separately written keys arriving within the window. Neither cause has been reproduced.

Contract tracks: [C04](04-characterize-provider-access-and-selection.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P06](../../multi-provider-chat/issues/01-offline-provider-routing.md); source-precedence decision for the mixed-source case.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-08, workflow under owner delegation: the seven cleared entries pass on `p07/w7-p07-save-reload-disconnect-provider`, built on P06's head `8a1287d` (code as checked at `bda50d0`) with C04's wave 7 merged in for its fixtures. This is not integration, and the Delivery boxes are left to Decide.
  - Commits:
    - `15544db`: the clearances, this ticket's Clearance and Blocked by lines, and the failing tests, with the new ports and types in place and their bodies left as `todo!()`.
    - `8621ac2`: the implementation.
    - `17b22e5`: the command menu fix that this round's differential found (below), with its tests.
  - Test first:
    - At `15544db`, 15 of the 233 unit tests failed. Thirteen failed with 'not yet implemented: P07'. The other two were Ratatui assertions: bare `/login` did nothing, and P06's no-access test now expects the key panel.
    - All 4 cli_auth tests failed there with empty stdout. The cli_root, cli_version and print tests passed.
    - The pseudo-console tests were not run at `15544db`.
    - For the fix in `17b22e5`, the new composer test failed before the fix with the command menu still open. The strengthened pseudo-console test failed at row 33 with the fix line removed.
  - Checks at `17b22e5`:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes: 234 unit, 4 cli_auth, 23 cli_root, 1 cli_version, 25 print (1 ignored) and 1 terminal_shell tests.
    - The pseudo-console lane (`-- --ignored`, serial lock) on the same source passes: terminal_access 3, terminal_composer 8, terminal_discovery 8, terminal_exit 5, terminal_help 11, terminal_model 5 and terminal_shell 11. The S6 print test against the local Ollama container passes too.
    - The real DPAPI is used by the credentials unit tests and by the relaunch pseudo-console test. A stand-in protector is used at S3 and in the Ratatui tests.
  - Differential: evidence `18f1a5d8-e815-4c7f-ae7a-705591405da2`.
    - The comparator's sha256 matched before the first run and after the last.
    - Run 1 checked Ryuzi at `8621ac2`. Runs 2 and 3 checked the source committed as `17b22e5`.
    - The refusing logger on 127.0.0.1:19230 saw only the comparator's 2 CONNECT attempts per keyed `auth status` run. Ryuzi made none.
    - Credential Manager target names were the same before and after.
    - Matched:
      - `auth logout` and `auth logout --json` with no credential: stdout byte for byte, empty stderr, exit 0.
      - `auth status`, JSON and `--text`, with and without `ANTHROPIC_API_KEY`: `loggedIn`, `analyticsDisabled`, `configDirectory`, `authMethod` none or api_key, `loginExpiresAt` null, `apiKeySource` ANTHROPIC_API_KEY, exit 1 or 0, empty stderr, and the key never printed.
      - The approval dialog for a changed key at relaunch: rows 1 to 11, with No focused first. Down and Up move the focus. Esc rejects the key and opens without it.
      - The `/login` menu's layout: the bottom panel with its rule, title, prompt, numbered options with the focus mark, and 'Esc to cancel'. After Esc, '❯ /login' and '⎿  Login interrupted' are shown over an empty composer.
      - Saved user settings with `"model": "claude-sonnet-4-6"` and an approved key: both send `/v1/messages` with that model and that key.
    - Not matched, then fixed in `17b22e5`: after Esc, Ryuzi drew the command menu (/login, /plugin, /reload-plugins) again under the transcript. Run 2 matched after the fix.
    - Deliberate, as the clearances state:
      - `auth status` reports a `providers` array.
      - It leaves out `apiProvider`, `projectsDirectory`, `consoleProfileSignInOffered` and the Proxy line.
      - It reads '<Name> API key:' and '/login in ryuzi'.
      - It writes no profile file.
      - The rejected or approved key is recorded as a keyed digest, not its last 20 characters (ADR 0010).
      - The menu lists Ryuzi's Providers with its own description.
      - The header shows the model's ID (ADR 0001, ADR 0007).
    - No comparator counterpart, checked at S3, S2 or S1 only:
      - the key panel, saving with DPAPI and reloading at relaunch (the comparator's `/login` offers account logins and takes no pasted key);
      - a DPAPI failure;
      - an environment key ahead of a saved one;
      - disconnecting one of two Providers;
      - access loss keeping the history.
  - Unverified:
    - A real CryptProtectData failure: only a refusing stand-in was used.
    - A blob moved to another Windows account: only a scrambling stand-in and a damaged real blob were used.
    - Print mode with a saved key.
    - `auth login`.
    - The approval dialog in the onboarding layout, its order against the trust dialog, and Ctrl+C on it.
    - Revocation reported by a Provider.
    - The effort half of the relaunch and the relaunch after `s` (entry 7). The comparator's '● high · /effort' row is not shown by Ryuzi.
    - The comparator's 'not used here … /config' row and its 'Once fixed' placeholder.
  - Redaction: the scan found no account name, host name or home path. The comparator's `machineID` in the three copied `.claude.json` files was replaced with `<machine-id>`, and this is recorded in the capture's REDACTIONS.md.
- 2026-12-08, workflow under owner delegation, fix round after the Standards review of `303abe8`. The review's verdict was changes: one blocking finding and four minor ones. The reviewer ran no comparator probe, so the review has no evidence ID of its own; it checked `303abe8` and, test first, `15544db`.
  - Commits:
    - `7937b39`: the key dialog's new place, three pseudo-console tests, the DPAPI copy guard, the doc comment and blank-line fixes, and the updated clearances ([P07-environment-key-approval](../clearances/P07-environment-key-approval.json), [P07](../clearances/P07.json)).
    - This comment.
  - Blocking (Standards): Ryuzi asked about the environment key before the trust dialog, where the comparator asks after it.
    - Fixed in `7937b39`. `session()` now asks about the key once no trust decision is due: after the trust dialog, before the invalid settings dialog, or before the composer when neither dialog is due.
    - The reviewer suggested asking after the whole decision loop. The comparator asks before the settings dialog instead (below), so the fix follows the comparator.
  - Comparator observation: evidence `e589b20d-e9ad-4c97-970f-7129ef15f93b`.
    - One run per case, the comparator beside Ryuzi built from the source committed as `7937b39`, in onboarded profiles with a key never answered before.
    - Untrusted Workspace: the trust dialog comes first. Yes, then the key dialog drawn from row 1. Esc rejects the key, the composer opens, and the exit status is 0. Matched.
    - Declining trust: exit 1 with the not-trusted message, no key dialog and no recorded answer. Matched, apart from the command name (identity).
    - Trusted Workspace with a project settings file that does not parse: the key dialog, then Settings Error; Continue opens the composer. Matched.
    - Ctrl+C on the key dialog: the footer row reads 'Press Ctrl-C again to exit'. The second Ctrl+C erases the dialog, leaves the cursor visible at row 0, column 0, and exits 1; no answer is recorded. Matched.
    - Not matched, and narrowed out in the clearance: the hidden cursor's position on a dialog drawn after another dialog. Ryuzi leaves it at row 39, column 119; the comparator leaves it at the dialog's footer. The cursor is not visible there.
    - Hygiene:
      - The comparator's SHA-256 matched before the first run and after the last.
      - The refusing logger on 127.0.0.1:19230 received no connection, and the mock received no request.
      - Credential Manager target names were the same 41 before and after.
      - The host name was replaced with `<host>` in 10 copied files and the comparator's `machineID` with `<machine-id>` in 15, 23 files in all, as the capture's REDACTIONS.md records. A second scan, ignoring case, found no account name, host name, home path or real-profile term, and the scan list was deleted.
  - Test first for the blocking fix:
    - With `303abe8`'s `src/adapters/input/tui.rs`, `trust_comes_before_the_environment_key` failed: the wait for the trust dialog did not match, because the key dialog came first.
    - With the key asked after the whole decision loop (the reviewer's placement), `the_environment_key_is_asked_about_before_the_settings_dialog` failed.
    - Both pass at `7937b39`.
    - `ctrl_c_twice_on_the_key_dialog_ends_the_launch_and_records_nothing` passed at `303abe8` too. It pins behaviour that was already right and is now observed on the comparator.
  - Minor findings:
    - `/login` cannot replace a saved key (Standards). Narrowed in [P07](../clearances/P07.json):
      - With a saved key, `/login <provider>` and the menu choice log in again with it, as P06's `/login <provider>` does.
      - A login sends no request (ADR 0021), so a mistyped key is saved, reported as logged in and found at the first Turn.
      - Replacing a saved key takes `/logout <provider>`, then `/login <provider>`.
      - Offering to replace a saved key at `/login` would change P06's `/login <provider>` contract, so it waits on the per-Provider login methods of the subscription logins (ADR 0014).
      - The slash menu's 'Switch Anthropic accounts' is the discovery fixture's description, not P07's.
    - The misplaced doc comment on `Dialog::first_focus`: fixed.
    - The DPAPI copy without a null guard: fixed. `take` returns an empty secret for a null buffer or a size of 0. The new test `an_empty_secret_round_trips_through_dpapi` passes with and without the guard, because DPAPI on this machine returned a buffer for the empty output. The null case is not reproduced.
    - The two missing blank lines: fixed.
  - Queued for characterize (C04), from evidence `e589b20d`, to be run twice per case for a fixture:
    - the key dialog's order against the trust dialog and the invalid settings dialog after onboarding;
    - declining trust with a key never answered;
    - Ctrl+C twice on the key dialog.
  - Checks at `7937b39`:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes: 235 unit, 4 cli_auth, 23 cli_root, 1 cli_version, 25 print (1 ignored) and 1 terminal_shell tests.
    - The pseudo-console lane (`-- --ignored --test-threads=1`, under the serial lock, with `RYUZI_TEST_PROXY` at the refusing logger) passes: terminal_access 6, terminal_composer 8, terminal_discovery 8, terminal_exit 5, terminal_help 11, terminal_model 5 and terminal_shell 11. The S6 print test against the local Ollama container passes too.
  - Unverified, replacing the list in the comment above:
    - A real CryptProtectData failure: only a refusing stand-in was used.
    - A blob moved to another Windows account: only a scrambling stand-in and a damaged real blob were used.
    - A null output buffer from DPAPI.
    - Print mode with a saved key.
    - `auth login`.
    - The approval dialog in the onboarding layout, where the comparator asks about the key before the trust dialog.
    - The key dialog's order and Ctrl+C on it as a fixture: observed once per case only (queued above).
    - Replacing a saved key at `/login`.
    - Revocation reported by a Provider.
    - The effort half of the relaunch and the relaunch after `s` (entry 7). The comparator's '● high · /effort' row is not shown by Ryuzi.
    - The comparator's 'not used here … /config' row and its 'Once fixed' placeholder.
- 2026-12-08, workflow under owner delegation, fix round after the Parity check of `5473465` (evidence `42dedd14-72af-4736-b3f0-075aa83ecf5d`). That check matched six entries and found one mismatch, on [P07-dpapi-failure](../clearances/P07-dpapi-failure.json).
  - Commits:
    - `e1d2869`: the fix, three new tests and the updated clearance [P07-dpapi-failure](../clearances/P07-dpapi-failure.json).
    - This comment.
  - Mismatch (Parity, `42dedd14`, checked `5473465`): with `credentials.json` as a folder, the save fails and the result row 'Couldn't save your Anthropic key: <path>: <reason> · Not logged in' is longer than the screen. Ryuzi cut it at the right edge at 120x40 and at 80x24, so the reason and 'Not logged in' were never shown. The Ratatui test passed only because its reason was short.
    - Fixed in `e1d2869`: every result row of a submitted entry now wraps instead of being cut, in a column that starts five cells in and ends at the right edge. The rows after the first start five cells in. Breaks follow the notice rules already measured: at single spaces, and a word longer than the column is broken by character.
    - Sources of the rule:
      - At 120 columns the comparator's /effort results wrap at 115 cells: `fixtures/selection/effort-command-120x40.json` rows 14-15, 24 and 27-28 (evidence `e9325cf3-6717-42a5-8ebe-851cb6f939f2`), and `effort-levels-and-ultracode-120x40.json` rows 11-12 (evidence `6fb4c80b-3339-4239-bbba-d423e2e38fd7`; corrected in wave 9, wave 7 finding 9).
      - For other widths, a static reading: the bundle's '⎿' row gives its text the screen width less its five-cell prefix.
      - A word longer than the column: the comparator's notices (evidence `72a1d676-6f4f-438c-959e-441df441dbe5`, long80).
    - The row is shared by every command result, so other long results (a `/model` save failure, for example) now wrap too. No existing test or fixture expectation changed.
  - Test first, each with `5473465`'s `src/adapters/input/tui/view.rs` and the new tests:
    - `a_long_result_wraps_five_cells_in_across_the_whole_width` (view.rs) failed: the /effort result came back as one row.
    - `a_save_failure_naming_a_long_path_is_shown_whole` (Ratatui, a folder in place of the file) failed: the result was one row, cut at the right edge.
    - `a_key_that_cannot_be_saved_is_reported_whole` (pseudo console at 120x40, then 80x24, a folder in place of `credentials.json`, and `ANTHROPIC_MODEL` set so that a later prompt is refused with 'Not logged in · Please run /login', as the Parity run reported) failed at 120x40: the result was one row ending '…\profile\creden'.
    - All three pass at `e1d2869`. The pseudo-console test requires every character of the row on screen, in order; where the rows break depends on the probe's path, so the break positions are pinned by the view.rs test.
  - Checks at `e1d2869`, with `RYUZI_TEST_ROOT`, TEMP and TMP under the probe root:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes: 237 unit, 4 cli_auth, 23 cli_root, 1 cli_version, 25 print (1 ignored) and 1 terminal_shell tests.
    - The pseudo-console lane (`--no-fail-fast -- --ignored --test-threads=1`, under the serial lock, with `RYUZI_TEST_PROXY` at the node's refusing logger) passes: terminal_access 7 (1 new), terminal_composer 8, terminal_discovery 8, terminal_exit 5, terminal_help 11, terminal_model 5 and terminal_shell 11. The S6 print test against the local Ollama container passes too. The lane ran on the committed source before a last doc-comment edit on `Entry::Submitted`; fmt, clippy and the unit tests ran after that edit.
    - The logger received no connection apart from its own self-test. No comparator ran in this round, so it has no evidence ID of its own.
  - Queued for characterize (C04, which holds the /effort fixtures), two runs per case: a '⎿' result longer than its column at 80 columns, and a word longer than the column inside one (for example `/effort <a long unbroken argument>` at 80x24). Both are inferred from the 120-column fixture and the static reading, not observed.
  - Unverified, replacing the list in the comment above:
    - A real CryptProtectData failure: only a refusing stand-in was used.
    - A blob moved to another Windows account: only a scrambling stand-in and a damaged real blob were used.
    - A null output buffer from DPAPI.
    - Print mode with a saved key.
    - `auth login`.
    - The approval dialog in the onboarding layout, where the comparator asks about the key before the trust dialog.
    - The key dialog's order and Ctrl+C on it as a fixture: observed once per case only (queued above).
    - Replacing a saved key at `/login`.
    - Revocation reported by a Provider.
    - The effort half of the relaunch and the relaunch after `s` (entry 7). The comparator's '● high · /effort' row is not shown by Ryuzi.
    - The comparator's 'not used here … /config' row and its 'Once fixed' placeholder.
    - Disconnecting one of two Providers at binary level: this build has only the Anthropic Provider, so it is checked at S3 and on the Ratatui backend only.
    - The comparator's wrapping of a '⎿' result at widths other than 120 columns, and of a word longer than its column (queued above).
- 2026-12-08, workflow under owner delegation: verified delivery of the seven cleared entries on `p07/w7-p07-save-reload-disconnect-provider` at `23ba5db88ed05cdf73206e134fbf489821842f48`, whose code is `e1d2869cbfca23327df02544df75baabb6cace25` (`23ba5db` changes only this ticket). The Parity, Standards and Spec checks of this workflow passed. Parity matched all seven entries (evidence `ef56fdbc-bde5-4dec-a319-ab6e33825edc`, which checked `23ba5db`). Standards and Spec approved with minor findings only. This is not integration: integration is pending with the owner, and `Integrated:` stays pending.
  - Commits:
    - `15544db`: the clearances and the failing tests.
    - `8621ac2`: the implementation. Its git note carries the verified result.
    - `17b22e5`, `7937b39` and `e1d2869`: the fixes.
    - `303abe8`, `5473465` and `23ba5db`: the records.
    - The branch starts at P06's `8a1287d` with C04's wave 7 merged in (`0a657eb`). main at `b04ea3c` is its ancestor.
  - Delivery boxes: neither is checked, and reconciling them is left to Decide.
    - First box. Entries 1 to 4 cover its behavior, and each was compared at its seams and matched: restart and access status, a DPAPI failure as an error, environment-only credentials never saved, and removing one Provider. But the box asks for a disposable Windows profile, and S6 asks for an isolated OS profile. The real DPAPI ran only in throwaway Ryuzi data directories under the probe root, on the current Windows account, through the `credentials.rs` unit tests and the relaunch pseudo-console test. Removing one of two Providers was checked at S3 and on the Ratatui backend only.
    - Second box. S3 was compared and matched. S6 was not run as the spec defines it: there was no isolated OS profile, and no live request with a saved key, which belongs to P11's route. None of the seven clearances names S6. The real-DPAPI checks above stand in only for S6's DPAPI half on this account.
    - Entry 7 is delivered only in part: its effort half and the relaunch after `s` are narrowed out. Decide should not count it as complete.
  - Parity: evidence `ef56fdbc-bde5-4dec-a319-ab6e33825edc`, at `23ba5db` (code `e1d2869`). The comparator and Ryuzi ran side by side in runs 1 and 2, piped and on the pseudo console. Results by entry:
    - Entry 1 ([P07](../clearances/P07.json)) matched.
      - `auth status`, `--json` and `--text`, with and without `ANTHROPIC_API_KEY`: the exit status, empty stderr, `loggedIn`, `analyticsDisabled`, `configDirectory`, `authMethod`, `loginExpiresAt` and `apiKeySource` all match, and the key is never printed.
      - Ryuzi only, checked against the clearance: a 105-character key shows as 105 bullets. `credentials.json` holds only the Provider's method and its DPAPI blob. After a relaunch, the header reads `claude-sonnet-4-6 · API Usage Billing` from the first frame, no request is sent at start, and the turn carries the saved key. `auth status` reports '/login managed key' with exit 0.
    - Entry 2 ([P07-dpapi-failure](../clearances/P07-dpapi-failure.json)) matched. It is Ryuzi only.
      - Setup: `credentials.json` is a folder, at 120x40 and 80x24, with a 69-character folder name in run 2.
      - The row 'Couldn't save your Anthropic key: <path>: Access is denied. (os error 5) · Not logged in' was shown whole each time. Nothing was saved. A later prompt was refused with 'Not logged in · Please run /login', and nothing was sent.
      - A blob with one changed digit, or plaintext hex in its place, gave the launch notice 'cannot be unprotected'. That Provider got no access, and `auth status` reported it without access, with exit 1.
    - Entry 3 ([P07-environment-key-approval](../clearances/P07-environment-key-approval.json)) matched on both products at 120x40: rows 0 to 39 and the hidden cursor are identical after identity substitution.
      - Cases: the key dialog, Down and Up wrapping the focus, trust first, declining trust, the dialog before Settings Error, Ctrl+C twice, and Yes, No and Esc with a relaunch.
      - Ryuzi's approved and rejected entries equal an independently computed HMAC-SHA256.
      - No file in any Ryuzi run held any part of a key. Ryuzi only: an environment key answered Yes was used ahead of a saved key, and one answered No left the saved key in use.
    - Entry 4 ([P07-disconnect-one-provider](../clearances/P07-disconnect-one-provider.json)) matched.
      - `auth logout` and `--json`, with no key, with an environment key and with a seeded profile, matched on both products: stdout byte for byte, empty stderr, exit 0. Ryuzi wrote nothing.
      - Ryuzi only: `/logout anthropic` emptied `credentials.json` to `{}` and kept the key answers and trust records, and a relaunch then had no access. `auth logout anthropic` gave the same line with exit 0. `auth logout bogus` gave 'Unknown provider: bogus' on stderr with exit 1. In a session using an environment key, `/logout` stopped using it, and the next launch used it again.
    - Entry 5 ([P07-login-menu-cancel](../clearances/P07-login-menu-cancel.json)) matched on both products: the menu's place and rows, Up and Down wrapping, a paste kept out of the draft, Esc giving '❯ /login' and '⎿  Login interrupted', the same composer rows 36 to 38, and '/login' in the history. Ryuzi only: Enter opened the key panel, and with a saved key, '1' logged in and the next turn carried that key.
    - Entry 6 ([P07-access-loss-keeps-history](../clearances/P07-access-loss-keeps-history.json)) matched. It is Ryuzi only.
      - After a mock-answered prompt, `/logout anthropic` cleared the Model from header row 2 and kept the transcript.
      - The next prompt was refused with 'No model selected · Run /model to choose one', and nothing was sent. It behaved the same with an environment key and `ANTHROPIC_MODEL` set.
    - Entry 7 ([P07-saved-model-relaunch](../clearances/P07-saved-model-relaunch.json)) matched on both products: the saved Model on header row 2 from the first frame, the turn sent to `claude-sonnet-4-6` with the key, and `settings.json` byte-identical after the relaunch. Ryuzi only: the key saved at `/login` with no environment key was used after the relaunch.
    - Deliberate differences, as the clearances state:
      - the `providers` array, and the dropped `apiProvider`, `projectsDirectory` and `consoleProfileSignInOffered` fields;
      - no Proxy line;
      - Ryuzi's wording and identity, and its Provider list (ADR 0001, ADR 0014);
      - no profile write (the comparator writes `.claude.json` and a backup);
      - a digest where the comparator keeps the key's last 20 characters (ADR 0010);
      - the comparator's '/config' refusal row and its 'Once fixed' placeholder;
      - the hidden cursor on a dialog drawn after another dialog.
    - A new difference, hidden and not compared under the fixture conventions: after the first Ctrl+C, the hidden cursor is at 11,119 on the comparator and at 11,34 on Ryuzi.
    - Out of P07's scope:
      - the comparator's helper requests to `claude-haiku-5-5`, and its validation request at `/model` (P06's `/model` contract);
      - the auto-mode banner and footer;
      - the exit's resume hint, which P06 narrowed.
    - Hygiene:
      - The comparator's sha256 was `22c67de3…a9a` before the first run and after the last.
      - Credential Manager kept the same 41 target names.
      - The refusing logger on 127.0.0.1:19230 saw 17 connections, all CONNECT `api.anthropic.com:443` from the comparator's keyed piped runs. It saw none from Ryuzi, and none during any pseudo-console run or test.
      - The host name was replaced with `<host>` in 154 copied files, as the capture's REDACTIONS.md records. The scan found no account name or home path.
  - Standards: no evidence ID, since no comparator ran. It reviewed `23ba5db` against P06's branch and approved.
    - Test first, in a temporary detached worktree:
      - At `15544db`, 15 new unit tests and all 4 cli_auth tests fail, and the other 218 unit tests pass.
      - At `e1d2869` without the `wrap::hard` call, `a_long_result_wraps_five_cells_in_across_the_whole_width` and `a_save_failure_naming_a_long_path_is_shown_whole` fail.
      - Without `self.list = None`, `a_command_run_from_the_menu_closes_it` fails.
    - Checks at `23ba5db`: fmt, Clippy with warnings denied, and `cargo test --locked` pass with the counts below. terminal_access passed 7 of 7 under the serial lock in 67.20 s.
  - Spec: no evidence ID, since no comparator ran. It reviewed `23ba5db` and approved.
    - Every cited fixture, ADR, plan, test and source path exists, and so does every cited evidence directory.
    - The conditions of ADR 0001, 0002, 0010 and 0014 are honored.
    - No gate Status cell moved.
    - At `23ba5db`, `cargo test --locked --bin ryuzi` (237 tests) and `--test cli_auth` (4 tests) pass.
  - Checks at `23ba5db` (code `e1d2869`), run by Parity in a scrubbed environment with `RYUZI_TEST_ROOT`, TEMP and TMP under the probe root:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes: 237 unit, 4 cli_auth, 23 cli_root, 1 cli_version, 25 print (1 ignored) and 1 terminal_shell tests.
    - The pseudo-console lane, run under the serial lock with `RYUZI_TEST_PROXY` at the refusing logger, passes: terminal_access 7, terminal_discovery 8, terminal_exit 5, terminal_help 11, terminal_model 5 and terminal_shell 11. The S6 print test against the local Ollama server passes too.
    - terminal_composer passed 7 of 8. P03's `lone_esc_hold_and_meta_pairs` failed once on its timing bound ('draft was drawn 87 ms after its write', bound < 20 ms) on a loaded machine, then passed 3 of 3 reruns under the lock. It is not a P07 test, and the implementer's run at `e1d2869` passed all 8.
  - Minor findings, not fixed on this branch:
    - Standards: `Shell::frame` reads and decrypts the saved key on every redraw, through `Chat::billing`, `Chat::credential` and `Protected::load`, and `route()` reloads it for each request. Nothing on screen is wrong.
    - Standards: when `credentials.json` cannot be updated, `Chat::logout` returns before it drops an approved environment key.
    - Standards: Ctrl+C does nothing while the `/login` menu or the key panel is open, as on P06's consent panel. The comparator's Ctrl+C on its login menu is not characterized; this is queued below.
    - Standards: the approval digest is an HMAC under a fixed label. That follows ADR 0010 as cleared, but anyone who can read `.ryuzi.json` can test a candidate key against it. Plaintext key buffers are not overwritten when dropped.
    - Standards: the CredentialStore port takes no method parameter, which subscription logins will need (ADR 0014).
    - Standards: a `view.rs` test uses a probe path as sample text, and a continuation line in `switch_rows` keeps an old indentation (cosmetic only).
    - Spec: no clearance maps S6 (see Delivery boxes above).
    - Spec: [P07-dpapi-failure](../clearances/P07-dpapi-failure.json) leaves `fixtures/selection/effort-levels-and-ultracode-120x40.json` rows 11-12 out of its evidence and read lists, though its `view.rs` test pins that fixture's exactly-full row. That fixture's evidence is `6fb4c80b-3339-4239-bbba-d423e2e38fd7`; the fix-round comment above gives `e9325cf3` for it.
    - Spec: entry 7 is delivered only in part (see Delivery boxes above).
  - Comparator observations outside any fixture, both in evidence `ef56fdbc`. Each is queued for C04 at two runs per case:
    - The '⎿' result wrap at 80x24 and 120x40: '/effort bogus', '/effort <141-character word>', and an argument that fills the column exactly.
      - One rule reproduced all 6 comparator rows and all 8 of Ryuzi's save-failure rows. The column is the width minus 5 cells, and breaks fall at spaces. A word too long for the column is broken by character; it starts on the row it follows unless that takes more rows. The space after an exactly full row is dropped.
      - Before this, [P07-dpapi-failure](../clearances/P07-dpapi-failure.json) relied on a static reading for these cases. The C04 entry queued above stays open until a fixture exists.
    - Esc on the key dialog records the key as rejected (2 runs). The clearance had this as a static reading only.
    - Also for C04: Ctrl+C on the comparator's `/login` menu (Standards).
  - Proxy port: Parity's refusing logger held 127.0.0.1:19230, so Standards could not bind its own. During Standards' pseudo-console run (07:47:18 to 07:48:28), the proxy was Parity's logger, which logged nothing in that window. The CONNECT entries Parity's logger recorded at 07:44:18 to 07:44:21 came after Standards' cargo runs had ended.
  - Unverified, replacing the list in the comment above:
    - Any run on a separate or disposable Windows account (S6's isolated OS profile), and a DPAPI blob moved to another account. Only a scrambling stand-in and a damaged real blob were used.
    - A real CryptProtectData failure: only a refusing stand-in protector and a real filesystem failure were used.
    - A null output buffer from DPAPI.
    - A live request with a saved key (S6, P11's route), and print mode with a saved key.
    - `auth login` and the other auth subcommands.
    - The approval dialog in the onboarding layout, where the comparator asks about the key before the trust dialog.
    - The key dialog's order, Ctrl+C on it, and Esc on it as a fixture. These were observed in `e589b20d` and `ef56fdbc` but are not yet characterized.
    - The hidden cursor on a dialog drawn after another dialog, and after the first Ctrl+C.
    - Replacing a saved key at `/login`.
    - Revocation reported by a Provider.
    - Disconnecting one of two Providers at binary level: this build has only the Anthropic Provider.
    - Entry 7's effort half and the relaunch after `s`. Ryuzi does not show the comparator's '● high · /effort' row.
    - The comparator's 'not used here … /config' row and its 'Once fixed' placeholder.
    - The comparator's '⎿' result wrap at widths other than 80 and 120 columns, and as a fixture at those two widths (queued above).
- 2026-12-08, integration under owner delegation: `w7/tip` (`be34837`), which carries `p07/w7-p07-save-reload-disconnect-provider` (`8f4042d`) and the [wave 7 report](../waves/w7.md), was merged into `main` with `--no-ff` as `219958a52c8e7c2fbb5ae152d305de3462b49396`, without conflict; its tree equals `w7/tip`'s. On that commit the root crate passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, and `cargo test --locked --no-fail-fast -- --ignored --test-threads=1` passes all 63 ignored tests, the pseudo-console lanes and the live S6 print lane; the three tools pass fmt, Clippy with `-D warnings` and their tests; and all 277 fixtures and 99 clearances parse. The [wave 7 report](../waves/w7.md#integration-and-gates) records the counts.
  - Integrated, delivered and verified: the seven cleared entries, as the Integrated line names them. Evidence: the parity check `ef56fdbc-bde5-4dec-a319-ab6e33825edc` at `23ba5db` (all seven matched). The first parity round, `b50763ae-0f92-4890-b342-097812f65cc9`, ran Ryuzi built from `303abe8` beside the comparator, before the fix round of the Standards review; no commit cited it before this one (wave 7 report, outcome table and finding 2).
  - Partial: entry 7's effort half and the relaunch after `s` are narrowed out and stay pending. The Delivery boxes stay unchecked, as the comment above leaves them: the first box asks for a disposable Windows profile and S6 for an isolated OS profile, and the real-DPAPI checks ran under the current Windows account, an owner confirmation the wave 7 report lists (finding 9).
  - The merged tree is not compared yet: the consolidation's `e94af5c` joined this branch's settings writer with P03's `/tui` no-op (wave 7 report, finding 5).
  - Accepted with the integration and left for P07's next cycle (wave 7 report, finding 9): one citation should read `6fb4c80b` instead of `e9325cf3`.
  - Open decisions in the delivery map, before P07's next cycle: D32 (logout with several Providers) and D33 (the Model after `/login`).
  - Still unverified: the items in the Unverified lists above.
- 2026-12-08, owner rulings under delegation:
  - [ADR 0035](../../../docs/adr/0035-log-out-of-the-active-provider-only.md) settles D32. `/logout` and `ryuzi auth logout` with no argument disconnect the active Provider only and print `Successfully logged out from your <Provider> account.`; a Provider ID argument disconnects that Provider instead. P07's next cycle changes bare `auth logout` from every Provider to the active one, adds bare `/logout`, and rewords `/logout <provider>`'s row from `Logged out of <Name>` to that line. What a bare logout does with several connected Providers and none active is still open.
  - [ADR 0036](../../../docs/adr/0036-one-model-resolver-for-print-and-interactive-modes.md) (D33) gives `auth logout` its active Provider through the shared resolver.
  - Confirmation (finding 9): the S6 DPAPI proof under the current Windows account is accepted for now. A check under a separate Windows account moves to [P50](64-close-the-release-scope-against-evidence.md).
  - Owner edit (finding 6): the save-failure test sample in `src/adapters/input/tui/view.rs` now uses the neutral path `D:\examples\sample-data\trial-1\…`, of the same length, so its wrapped rows are unchanged, and the unit test passes.
- 2026-12-09, owner rulings under delegation: the owner edit of [ADR 0035](../../../docs/adr/0035-log-out-of-the-active-provider-only.md) settles a bare logout with several Providers connected and none active. It disconnects nothing, lists the connected Providers, each with its ID, and says to use `ryuzi auth logout <provider-id>` or `/logout <provider-id>`. `ryuzi auth logout` then exits 1. P07's next cycle words the list in its clearance and tests both forms. One connected Provider with none active in a build with several Providers, and a bare logout with no Provider connected, are not covered; P07's next cycle proposes them.
- 2026-12-10, workflow under owner delegation, wave 9 (P07's cycle 2) on `p07/w9-p07-logout-effort-relaunch`. This is not integration: `Integrated:` and the Delivery boxes are left to Decide and Integrate.
  - Base: P06's wave 9 head `7ddb044`, where P06's ten wave 9 clearances passed their checks (evidence `06ec11a1`); their integration is pending with the owner. `p07/w7-p07-save-reload-disconnect-provider` and `main` (`c6633a9`) are already ancestors of that head, so no merge was needed.
  - Eligibility: D0 is Approved; M1 does not hold the ticket back (ADR 0029); the contracts are ADR 0035 with its owner edit, ADR 0036, `fixtures/access/auth-logout-no-credential.json` and `fixtures/access/status-and-logout-interactive-120x40.json`.
  - Scope, by entry of this cycle:
    1. ADR 0035's bare logout and the reworded named forms: delivered ([P07-bare-logout-active-provider](../clearances/P07-bare-logout-active-provider.json)).
    2. ADR 0035's owner edit and the two cases it leaves open: delivered at S3 and on the Ratatui backend ([P07-bare-logout-no-active-provider](../clearances/P07-bare-logout-no-active-provider.json)). The two open cases are implemented as proposed below and stay unverified until Decide rules. None of them is reachable at binary level, since this build has one Provider.
    3. The effort half of the relaunch, `/model`'s effort keys and `/effort`: not delivered (below).
    4. The relaunch after `s`: not delivered (below).
    5. Wave 7 finding 9: done. The fix-round comment above now cites `6fb4c80b` for `effort-levels-and-ultracode-120x40.json` rows 11-12, and [P07-dpapi-failure](../clearances/P07-dpapi-failure.json) lists that fixture and its evidence, as Spec's minor finding asked.
    6. Regression parity of the seven integrated entries on the merged code: delivered ([P07-regression-parity](../clearances/P07-regression-parity.json)).
  - Commits:
    - `4c15386`: the clearances, the citation fix, the failing tests, and `BareLogout` with `Chat::logout_active` left as `todo!()`.
    - `8b4d559`: the implementation.
    - `c1783358`: a correction to `Chat::logout_active`'s doc comment, which named the owner edit's case as proposed. The code is otherwise `8b4d559`'s.
    - This comment.
  - Behavior delivered:
    - `Chat::logout_active` logs out of the Active Model's Provider, as naming it would. A chat with one Provider treats that Provider as active even with no Model.
    - With several Providers and none active:
      - one connected Provider counts as active (proposal a);
      - several connected Providers are listed and nothing changes;
      - with none connected, there is nothing to log out of (proposal b).
    - Bare `/logout` in the shell: one result row, 'Successfully logged out from your <Name> account.' The history stays and the shell goes on. `/logout <provider>` now uses the same line in place of 'Logged out of <Name>'.
    - Bare `ryuzi auth logout` logs in to every Provider with a credential and selects the configured Model (`ANTHROPIC_MODEL`, then the settings files' `model`) as an interactive launch does, then logs out of that Model's Provider. The adapters connect without a request (ADR 0021). Its answers:
      - the line, or with `--json` `{"message":…}`, on stdout, exit 0;
      - the list on stderr, exit 1;
      - for proposal b, the line 'No provider is connected, so there is nothing to log out of.' on stdout, exit 0.
    - The list reads 'Several providers are connected and none is active, so none was logged out:', then '<Name> (<id>)' per connected Provider (two spaces in on stderr, five cells in as result rows), then 'Use ryuzi auth logout <provider-id> or /logout <provider-id> to log out of one.'
  - Test first, at `4c15386`:
    - 12 of 339 unit tests failed. Ten failed with 'not yet implemented: P07': the six new chat tests, the two new Ratatui tests and the selection and CLI wording tests. The other two were Ratatui tests that still showed 'Logged out of Anthropic'.
    - 2 of 5 cli_auth tests failed with empty stdout, because the binary panicked at the stub; the other 3 passed.
    - The new pseudo-console test failed at its step 20, the wait for the logout line.
  - Checks at `8b4d559` and again at `c1783358`, with `RYUZI_TEST_ROOT`, TEMP and TMP under the probe root:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes: 339 unit, cli_auth 5, cli_root 23, cli_version 1, print 28 (1 ignored), stream_json 21 (2 ignored), terminal_discovery 2 (15 ignored) and terminal_shell 1 (11 ignored).
    - The ignored lane at `c1783358` (`--ignored --test-threads=1`, `RYUZI_TEST_PROXY` at the node's refusing logger, which received no connection) passes:
      - Without the serial lock, since these tests compare no millisecond bounds: terminal_access 8 of 8 (the new test included), print 1 and terminal_live 1 (the live S6 tests against the local Ollama server), stream_json 2, terminal_discovery 15, terminal_help 11, terminal_model 6 and terminal_shell 11.
      - Under the serial lock (held 11:16:29 to 11:39:55): terminal_composer 8, terminal_default_renderer 13 and terminal_exit 6.
    - The logs are in the differential's evidence, under `checks/`.
  - Differential: evidence `19b89dbe-0ec6-4815-bf4d-d5bfb64d699d`, which checked Ryuzi built from `8b4d559` (the same code as `c1783358`).
    - The comparator's sha256 was `22c67de3…a9a` before the first run and after the last.
    - ADR 0035, piped, runs 1 and 2: `auth logout` and `--json` with `ANTHROPIC_MODEL` set to `claude-sonnet-4-6` or to `openai::gpt-5` matched byte for byte in all 12 pairs (stdout, empty stderr, exit 0).
    - ADR 0035, interactive `/logout`, with an approved environment key and with no credential, runs 1 and 2:
      - The comparator clears the screen, prints 'Successfully logged out from your Anthropic account.' on row 1 and exits 0.
      - Ryuzi shows the same text as the result row of '❯ /logout' (rows 6 and 7) and keeps the shell open. The next prompt is refused with 'No model selected · Run /model to choose one', and it exits 0 after Ctrl+C twice.
      - The comparator's exit, cleared screen, onboarding reset and removed key approvals are single-account effects that ADR 0035 does not copy.
    - Ryuzi only, run 1: with a key saved at `/login` and a Model set, bare `/logout` cleared header row 2 and kept the transcript. `/logout anthropic` gave the same line, and `credentials.json` became `{}`. `auth status --text` then reported no key (exit 1), and `auth logout`, `--json` and `auth logout anthropic` gave the line (exit 0).
    - Regression of `ef56fdbc`'s cases. Every verdict of `ef56fdbc` held, with `/logout anthropic` now reading ADR 0035's line:
      - `auth status` JSON matched in 6 of 6 pairs on `loggedIn`, `analyticsDisabled`, `configDirectory`, `authMethod`, `loginExpiresAt`, `apiKeySource`, the exit status and empty stderr. The text forms differ only as the clearance states.
      - `auth logout` matched byte for byte in 8 of 8 pairs.
      - Pseudo-console screens: 26 of 28 checks matched row for row. The other two are stated differences:
        - the login menu's options (Ryuzi's one Provider in place of three login methods);
        - the relaunch header (identity, and the Model ID in place of the catalog label, with no effort notice).
      - The hidden cursor differs where `ef56fdbc` recorded it.
      - The turns went to `claude-sonnet-4-6` with the launch key.
      - Yes, No and Esc on the key dialog were recorded as HMAC-SHA256 digests; Ctrl+C and declining trust recorded nothing.
      - No Ryuzi file or screen held any part of a key.
      - The Ryuzi-only cases matched `ef56fdbc`'s results, including the save-failure row at 80x24 with a 69-character folder name.
    - Hygiene:
      - The refusing logger on 127.0.0.1:19250 saw 17 `CONNECT api.anthropic.com:443` connections, all during the comparator's keyed piped runs, as in `ef56fdbc`. It saw none from Ryuzi and none from any pseudo-console run.
      - The git egress guard (`GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0`, a logging `GIT_SSH_COMMAND` stub that exits 255; PATH held no git) logged nothing.
      - Credential Manager kept the same 41 target names before and after each batch.
      - Redactions, recorded in the capture's REDACTIONS.md: the host name became `<host>` in 95 of the comparator's files, and its `machineID` became `<machine-id>` in 123. No account name or home path was found, and a second scan found none of them.
  - Proposed for Decide: the two cases ADR 0035 leaves open, implemented as proposed and pinned by tests.
    - (a) One connected Provider with none active, in a build with several Providers. That Provider counts as active, as the single Provider of a one-Provider build does. A bare logout disconnects it and prints its line; `auth logout` exits 0. Rationale: it is the only access the user has, so naming it adds nothing. The alternative is to list it as in the several-Providers case, with exit 1.
    - (b) No Provider connected, in a build with several Providers. Nothing is logged out. The row, or `auth logout`'s stdout, reads 'No provider is connected, so there is nothing to log out of.', and `auth logout` exits 0, as the comparator's logout with nothing stored succeeds. A saved key that cannot be read leaves its Provider unconnected. It stays until that Provider is named.
  - Not delivered, and proposed for Decide: effort and the session-only choice. Each of these fixtures depends on the comparator's built-in catalog in every screen, saved value and request parameter:
    - `model-picker-effort-120x40`, `model-picker-effort-nondefault-120x40`;
    - `effort-command-120x40`, `effort-levels-and-ultracode-120x40`, `effort-save-unsupported-level-120x40`;
    - the effort half of `relaunch-after-model-effort-save-120x40`;
    - `relaunch-after-session-only-120x40`, `model-picker-session-only-120x40`, `model-picker-session-only-effort-120x40`.

    The catalog supplies the picker's five entries with their labels, descriptions and prices; each Model's effort levels; and each Model's default level (medium for `claude-opus-5-5`, high for `claude-sonnet-4-6`). ADR 0001 forbids a built-in list. ADR 0034 puts levels, defaults and the cap in the Provider's listing or Provider settings, and neither exists yet for effort. This build's only adapter, Anthropic's, reads no catalog (`connect` returns an empty one, so a launch sends nothing, ADR 0021), and no setting describes a Model's levels. A picker would therefore list no other Model to reach with `s` or the arrows. Three points need a ruling:
    1. **The bare `/model` picker's entries for a Provider that lists none.** Options:
       - (i) read the Provider's model listing (Anthropic's `GET /v1/models`) when the user opens the picker. ADR 0007 would have to allow this as a user-run listing request that carries no Session content and goes to no model. When it fails, the picker would list the Models in use.
       - (ii) list Models from user configuration only, a per-Provider list in Ryuzi's settings.
       - (iii) list only the Models in use: the Session's, the launch's configured one and the saved `model` setting.

       Recommended: (i), with (iii) as its offline fallback. Each ID is shown unchanged, and as `<provider>::<id>` when the build has several Providers.
    2. **A Model's effort levels and default.** The values of `output_config.effort` (low, medium, high, xhigh, max) are the Anthropic API's own. Which of them a Model takes, its default, and what replaces a level it does not take are catalog data. Options:
       - (i) from the Provider's listing when it reports them, else from Provider settings in Ryuzi's user settings;
       - (ii) from Provider settings only;
       - (iii) every Model of the Provider offers the API's whole list with no default shown, and a level a Model rejects fails its Turn visibly.

       Recommended: (i). A Model with neither shows the comparator's measured row '○ Effort not supported for <Model>' (`fixtures/terminal/model-origin-display.json` row 37), `/effort` says so, and its requests carry no `output_config.effort`. The start-up effort notice ('◐ medium · /effort', row 35 of every composer fixture) follows the same source.
    3. **Per-Provider storage of effort and scope of a session-only choice.** Recommended:
       - A saved effort goes to user settings as `modelSettings["<provider>::<id>"].effortLevel`. The comparator keys by the bare ID. Qualifying the key keeps two Providers that serve the same ID apart, and Ryuzi's settings layout is its own (ADR 0004).
       - `/effort <level>` and the picker's Enter save the effort for the Model in effect. `max` stays session-only, as measured.
       - A session-only choice (`s`, `/effort max`, Enter at Max) applies to this Session and is never written. The Session keeps one Active Model, as now.
       - A session effort follows the Session across Models of the same Provider, as the comparator shows it on every entry. It is dropped when the Active Model moves to another Provider, whose levels may differ. A level the new Model does not take is replaced as ADR 0034 says.
       - A relaunch starts from the saved and configured selection only, as both relaunch fixtures measure.

    Ultracode also attaches the comparator's bundled workflow content and system instruction, a feature of its own. It needs its own ruling; compare ADR 0038's treatment of hosted commands.
  - Unverified, in addition to the lists above:
    - A second Provider at binary level: the active-Provider choice among several Providers, the list and proposals a and b are checked at S3 and on the Ratatui backend only.
    - Proposals a and b, until Decide rules.
    - Effort, `/effort`, the picker's effort keys and `s`, the effort half of the relaunch and the relaunch after `s`: not delivered (three points above).
    - `auth logout`'s active Provider when a Provider's `connect` makes a request: no such adapter is on this base. Bare `auth logout` logs in as a launch does, so a future adapter that reads its catalog at login would make that request here too.
- 2026-12-09 (wave 9; checked and recorded on 2026-12-10), workflow under owner delegation: verified delivery of P07's wave 9 entries on `p07/w9-p07-logout-effort-relaunch` at `eb6cca23b93dee8c76a0ae17a9abc78d58d5f4b1`. The code is `c1783358ceb3be634dadd1cd3843ccda43602f70`'s, which differs from the implementation `8b4d559ba8d83b5760f4e22f68397ef76ab9bca3` only by one doc comment; `eb6cca2` changes only records. The Parity, Standards and Spec checks of this workflow passed:
  - Parity matched every entry with a clearance on the branch and every regression case (evidence `61fd4a94-43ca-4f0d-9dcc-ad70d642efeb`, a check of `eb6cca2` with Ryuzi's release build of that HEAD beside the base `7ddb044`, built from `git archive`).
  - Standards approved `p06/w9-p06-single-resolver-print-submit...eb6cca2` and Spec approved `eb6cca2`, each with minor findings only. Neither names an evidence ID: Standards ran no comparator and created no evidence directory, and Spec ran no probe and no test.
  - This is not integration: integration is pending with the owner.
  - Delivery boxes: no change. Neither box was compared and matched as a whole in this cycle. The first asks for a disposable Windows profile: the owner accepted the current-account DPAPI proof for now and moved the separate-account check to P50, but the box keeps its wording, and its 'removing one Provider' half is checked at S3 and on the Ratatui backend only. The second asks for every listed seam, S6 included, and entry 7 is still partial. Reconciling them stays with Decide, as the 2026-12-08 comments leave it.
  - Entries compared and matched by Parity (`61fd4a94`). The comparator's sha256 matched the pin before the first probe (11:43:27 +07:00), in every batch guard and after the last (15:07:22).
    - [P07-bare-logout-active-provider](../clearances/P07-bare-logout-active-provider.json):
      - Piped `auth logout` and `--json`, both products, runs 1 and 2, under 13 conditions: no settings; `ANTHROPIC_MODEL` set to `claude-sonnet-4-6`, `openai::gpt-5` or `nowhere::some-model`; an environment key with and without a Model; a user settings Model; a trusted project and local settings Model; an untrusted project Model; an invalid project settings file; an invalid user settings file; a seeded profile. 26 of 26 pairs were byte-identical: the comparator's line and LF, or its JSON object and LF, on stdout, empty stderr and exit 0. Workspace, home and temp effects were equal after the project-folder identity substitution, and no stream held any part of a key. Ryuzi wrote nothing in the profile, as the clearance states; the comparator wrote `.claude.json` and a backup (its layout). The base build gave the same bytes in 13 of 13.
      - Interactive `/logout` (`fixtures/access/status-and-logout-interactive-120x40.json`), with an approved environment key and with no credential, runs 1 and 2. The comparator cleared the screen, printed 'Successfully logged out from your Anthropic account.' on row 1 and exited 0; its second launch showed its first-run reachability-failure screen and exited 1. Ryuzi showed '❯ /logout' and '  ⎿  Successfully logged out from your Anthropic account.' on rows 6 and 7, kept the shell open, refused the next prompt with 'No model selected · Run /model to choose one', exited 0 after Ctrl+C twice, and its second launch opened the composer. These are the clearance's stated ADR 0035 differences: no exit, no onboarding reset, key approvals kept. Neither product made a provider request, workspace and temp effects were equal, and runs 1 and 2 agree step for step for each product. The base build's bare `/logout` did nothing.
      - Ryuzi only, as the clearance states: with a key saved at `/login` and a Model set, bare `/logout` cleared header row 2 and kept the transcript, and the next prompt was refused with nothing sent. `/logout anthropic` gave the same line, and `credentials.json` became `{}`. `auth status --text` then reported no key (exit 1); `auth logout`, `--json` and `auth logout anthropic` gave the line (exit 0); `auth logout bogus` gave 'Unknown provider: bogus' on stderr (exit 1). With an approved environment key over a saved key, bare `/logout` removed the saved key and stopped using the environment key in that process, and the next launch used the environment key again.
      - The pseudo-console test `a_bare_logout_disconnects_the_active_provider_and_keeps_the_session` passes.
    - [P07-bare-logout-no-active-provider](../clearances/P07-bare-logout-no-active-provider.json): no comparator counterpart, since the comparator has one account and this build one Provider. Its seams are S3, the Ratatui backend and CLI unit tests, and its wording is Ryuzi's own. The six tests it names pass at `eb6cca2`, and so do the other new chat logout tests (`logs/tests-named-unit.log` in `61fd4a94`). Its comparator-facing analogue, a logout with nothing stored exiting 0, matched under the entry above. Proposals (a) and (b) are implemented and stay unverified until Decide rules, as the clearance says; this follows `06ec11a1`'s precedent for P06's two-Provider rules.
    - [P07-regression-parity](../clearances/P07-regression-parity.json), `ef56fdbc`'s cases:
      - `auth status` and `auth logout` piped, both products: every run equals the same run of `ef56fdbc`. The only difference is the seeded case's state file, 4 bytes longer on both products because the run path is 4 characters longer. `auth logout` was byte-identical across products in 4 of 4.
      - Pseudo-console screens: 26 of 28 checks equal row for row. The other 2 are the stated login-menu options and identity logo row, as in `ef56fdbc` and `06ec11a1`.
      - key-ctrl-c, under the serial lock: both products exited by themselves with code 1 after Ctrl+C twice (gaps 787 and 790 ms), and the screens were equal.
      - The Ryuzi-only cases equal the base's run (`06ec11a1`) except `/logout anthropic`, which now prints ADR 0035's line, as this clearance expects. In run 2 the save-failure screens with the 69-character profile folder were equal once the run directory was named.
    - [P07-dpapi-failure](../clearances/P07-dpapi-failure.json), wave 7 finding 9 (records only): `fixtures/selection/effort-levels-and-ultracode-120x40.json` carries evidence `6fb4c80b-3339-4239-bbba-d423e2e38fd7`, and its rows 11-12 wrap at 115 cells, five cells in. The amended clearance and the fix-round comment above cite that evidence ID.
    - [P07-saved-model-relaunch](../clearances/P07-saved-model-relaunch.json), wave 9 amendment (narrowing text only): saved-model-relaunch, rerun as a regression case, matches apart from the stated identity row and is the same as in `ef56fdbc`.
  - Not compared, and not part of the verdict: the effort half of `relaunch-after-model-effort-save-120x40`, `model-picker-effort-120x40`, `model-picker-effort-nondefault-120x40`, `effort-command-120x40`, `effort-levels-and-ultracode-120x40` and `effort-save-unsupported-level-120x40`, and the relaunch after `s` (`relaunch-after-session-only-120x40`, `model-picker-session-only-120x40`, `model-picker-session-only-effort-120x40`). No clearance exists for them on the branch; the three points proposed in the comment above wait on Decide.
  - Regression (Parity, `61fd4a94`). The branch changes main.rs, cli.rs, selection.rs, composer.rs, conversation.rs and chat.rs, so every cleared entry from P01 to P08 whose source names one of them was rerun, each beside its cleared baseline:
    - Print and CLI, three targets (comparator, HEAD and base `7ddb044`). P06's 58 in-scope print cases give the same verdicts as `06ec11a1` in 58 of 58. Of the 95 P05 and P08 regression cases, 60 match and 35 differ exactly as the base does; HEAD differs from base in 0, and statuses equal `06ec11a1`'s in 95 of 95. Of 48 P01 argument lists, 25 match and 21 differ as the base does; in the other 2 HEAD prints the commit line that the archive-built base cannot, and statuses equal `06ec11a1`'s in 48 of 48. Stderr first-read: HEAD equals the comparator and the base in 11 of 11. Leftover print cases: HEAD equals base in 10 of 10, with 0 regressions.
    - P01's S1 harness: 239 cases, 726 runs and 2336 checks, failing the same 5 comparator-side checks as before. S2: 16 runs and 127 checks, 0 failed. P05's probe: 65 verdict lines identical to `06ec11a1`'s.
    - P02: 47 launch pairs with the same lines as `06ec11a1`; only the observed hint times differ.
    - P03, `108484ee`'s driver: 86 untimed cases with 0 differing items, and 15 timed cases under the lock. kp-mid differed in run 1 because the capture's snapshot missed the comparator's own footer redraw; its raw bytes equal `06ec11a1`'s, and reruns 2 and 3 under lock session 2 gave 0 differing items. Of 101 Ryuzi captures, 98 equal the base's run; the other 3 differ only in whether a timed exit hint was still on screen at a snapshot, and their whole output streams are byte-identical to the base's.
    - P03 and P06 cases of the p3b driver: 19 pool cases with every line equal to `06ec11a1`'s. Of 30 serial cases under the lock, 29 had 0 diff. escpairs differed in run 1 only by snapshot timing, and Ryuzi's output bytes in that second equal the base's; its reruns 2 and 3 gave 0 diff.
    - P04: 42 pool cases, 3 serial cases, and wave 8's 33 launches and hosted120 equal `06ec11a1`'s. mention80, breadth120 and atopen2120 have fewer 'tied' masks, because the comparator's tie order now equals Ryuzi's. 43 of 43 Ryuzi P04 captures equal the base's run.
    - P06 interactive: 13 untimed cases show `cf36ea9b`'s differing row pairs plus two comparator-side items, the footer suffix in a-project-haiku and a clock minute rollover in b-model-arg. Effects were equal in 15 of 15. The two stream cases under the lock had the same stream order as `06ec11a1`.
    - P08 interactive, 10 cases under the lock. In this session the comparator sent its session-title request to `claude-opus-5-5` in 10 of 10 cases, which set no `ANTHROPIC_MODEL`; `06ec11a1` saw `claude-haiku-5-5`. The mock's `--target-model claude-opus-5-5` therefore gave the scripted reply to the title request, and the comparator's turn got 'ok'. Ryuzi's captures were instead compared step by step with `06ec11a1`'s comparator captures of the same pinned build under identical conditions: 0 row, style, cursor, mode and final-state differences in 9 of 10, and think120's 6 rows are the fixture's `{blink}` cells. Ryuzi HEAD against the base's run: 0 differences in 10 of 10. Effects and history were equal in 10 of 10.
    - Live lanes: terminal_live, print 1 and stream_json 2 pass against the shared Ollama server.
  - Commits:
    - `4c15386` (the clearances, the citation fix, the failing tests and the stubs), `8b4d559` (the implementation), `c178335` (the doc comment) and `eb6cca2` (the records).
    - The git note on `8b4d559` carries the verified result. The commit that adds this comment records the delivery.
  - Checks of this cycle, each with the commit it checked:
    - Independent: Parity `61fd4a94-43ca-4f0d-9dcc-ad70d642efeb` at `eb6cca2` (code `c178335`; match). The Standards and Spec checks of `eb6cca2` name no evidence ID.
    - The implementer's: differential `19b89dbe-0ec6-4815-bf4d-d5bfb64d699d` at `8b4d559` (the same code as `c178335`), which also holds the test-first logs at `4c15386` and the lane logs at `c178335` under `checks/`.
  - Test first: at `4c15386`, 12 of 339 unit tests, 2 of 5 cli_auth tests and the new pseudo-console test (at its step 20) failed, as the comment above records. Standards reproduced this in a temporary detached worktree:
    - 10 unit tests hit the `todo!` stubs, and 2 still expected the old 'Logged out of' row;
    - `a_bare_auth_logout_keeps_the_measured_bytes_whatever_model_is_configured` and `auth_logout_with_no_credential_still_succeeds` failed;
    - `a_bare_logout_disconnects_the_active_provider_and_keeps_the_session` failed at step 20.
    - In the same worktree at `eb6cca2`, that test passes, and terminal_access passes 8 of 8 with `--test-threads=1`.
  - Checks at `eb6cca2` (code `c178335`), with `RYUZI_TEST_ROOT`, TEMP and TMP under the probe root and provider and session variables removed:
    - Parity and Standards each ran `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` (Parity with `--offline`) and `cargo test --locked`. All pass: 339 unit, 5 cli_auth, 23 cli_root, 1 cli_version, 28 print (1 ignored), 21 stream_json (2 ignored), 2 terminal_discovery and 1 terminal_shell.
    - Parity passed the ignored lane under the serial lock: terminal_live 1, terminal_shell 11, terminal_model 6, terminal_access 8 (the new test included), terminal_composer 8, terminal_default_renderer 13, terminal_exit 6 and terminal_help 11, plus the live Ollama print (1) and stream_json (2) tests. terminal_discovery passed 14 of 15: `the_mention_list_in_git_workspaces` refused Parity's test root, whose path supplies the letters of 'app', and passed when rerun with a root that does not. That test file is unchanged by this branch (finding below).
    - Standards: run with the default parallel threads, terminal_access failed once, in the older `an_environment_key_is_asked_about_once_and_never_saved` at step 12. It passed alone twice and in the serial run, so this looks like contention between pseudo-console runs, not a regression. Standards' refusing logger at its assigned port received no connection, and its git ssh stub logged nothing.
    - Spec reran nothing; it relied on the recorded checks and the README of `19b89dbe`.
    - No tool under `tools/` changed.
  - Review findings, Standards (minor, none blocking, none changed in this cycle):
    - `configured_model()` in main.rs builds the same Model sources as the shell in `tui::conversation`: no option, `ANTHROPIC_MODEL`, then `settings::model_settings(cwd)`. It matches the shell today, but nothing ties the two copies together, so a later change to the shell's sources would silently break ADR 0035's 'the Model a launch would select'. A shared helper would keep them in step.
    - `cli::unnamed_logout` finds the Provider lines by their positions in `selection::no_active_provider`'s output. Passing the indent, or returning the first line, the Provider lines and the last line apart, would be less fragile.
    - `BareLogout` also carries the named forms' result; a name such as `LogoutOutcome` fits both uses.
    - GLOSSARY.md lists 'Active provider' under _Avoid_ (in the Active Model entry), while ADR 0035, ADR 0036 and the new code say 'the active Provider'. The code follows the accepted ADRs; bringing the glossary in line is listed for Decide.
    - `auth_logout_answers_a_bare_logout_that_disconnected_nothing` also asserts the 'Successfully logged out' line, so its name covers only part of what it checks. selection.rs now also holds the logout wording; its module doc was updated.
    - The wave 9 comment above names the logger by its port number, where records should say 'the node's assigned port'. Left as written, like the 2026-12-08 comments.
    - Scope: entries 3 and 4 were left out (Spec's second finding).
  - Review findings, Spec (minor):
    - [P07-disconnect-one-provider](../clearances/P07-disconnect-one-provider.json) still says bare `auth logout` logs out of every Provider of the build. ADR 0035 and [P07-bare-logout-active-provider](../clearances/P07-bare-logout-active-provider.json) replace that rule, and [P07-regression-parity](../clearances/P07-regression-parity.json) records the replacement, but the integrated clearance carries no note that it is partly superseded. Listed for Decide.
    - Entries 3 and 4 were not delivered, though wave 8's plan scheduled them for this cycle. The narrowing is justified by the register's line 435, ADR 0001 and ADR 0034: Ryuzi has no catalog and no Provider settings, and `Anthropic::connect` returns an empty catalog. It is recorded honestly in the Blocked by line, the comment above and [P07-saved-model-relaunch](../clearances/P07-saved-model-relaunch.json). Decide must rule on the three points and on Ultracode before the work is scheduled again.
    - [P07-bare-logout-no-active-provider](../clearances/P07-bare-logout-no-active-provider.json)'s entry reads 'with the proposed rules', which can look as if (a) and (b) were cleared. If Decide picks the alternative for (a), listing the Provider with exit 1, the code changes and so do two unit tests and one Ratatui assertion.
  - Harness and test findings for the orchestrator (Parity), outside P07's code:
    - P08's interactive drivers that pass `--target-model` for the default model need `ANTHROPIC_MODEL` set to stay valid, since the comparator's title-request model varied between sessions (above).
    - `the_mention_list_in_git_workspaces` (tests/terminal_discovery.rs) refuses a test root whose path contains the letters of 'app' in order. That breaks the rule that no test outcome depends on the root's letters; it belongs to the ticket that owns the test.
  - For Decide, carried and added:
    - proposals (a) and (b) for the cases ADR 0035 leaves open;
    - the three effort and session-only points, and Ultracode (comment above);
    - the glossary's 'Active provider' against ADR 0035 and ADR 0036 (Standards);
    - a partly-superseded note on [P07-disconnect-one-provider](../clearances/P07-disconnect-one-provider.json) (Spec);
    - the Delivery boxes' wording against the owner's move of the separate-account check to P50 (above).
  - Conditions and hygiene of `61fd4a94`:
    - Conditions: fresh workspace, home, profile, app data, TEMP and TMP per run under the probe root, with no instruction file, `.ryuzi`, `.claude` or `.git` in any ancestor (checked before every batch); an environment built from scratch with a PATH of system folders; the git egress guard, whose stub never ran; the refusing logger at Parity's assigned port; a loopback mock at each run's `ANTHROPIC_BASE_URL` where a case sends a prompt; dummy keys only.
    - Credential Manager held 41 target names before and after every batch. No process was left, and the probe folders are deleted.
    - The logger saw only comparator traffic and the drivers' liveness checks, none from Ryuzi: 16 `CONNECT api.anthropic.com:443` from the comparator's keyed piped runs, 8 CONNECTs to `api.anthropic.com` and `platform.claude.com` from its second launches' reachability checks, 9 from the P07 regression's keyed comparator runs, 120 `CONNECT downloads.claude.ai:443` at its interactive launches, and 15 `POST /v1/messages?beta=true` from the cleared p3b escpairs and P04 dismiss120 drivers, which point the comparator's base URL at the proxy. Neither Ryuzi build holds those hosts, 'CONNECT ' or 'beta=true'.
    - Redaction, recorded in the capture's REDACTIONS.md: the host name became `<host>` in 907 files, the comparator's `machineID` became `<machine-id>` in 1094, the home path became `<home>` in 10 places in five driver tracebacks, and dummy keys became `{dummyKey}` in 1664 places; 212 comparator session key files were withheld. The real-profile scan found no real-profile content (its one hit is a skill bundled in the comparator itself), the scan list was deleted, and the final scan found no account name, host name or home path.
  - Observed, not compared (`61fd4a94`): piped `auth logout` took 0.240-0.302 s on the comparator (26 runs), 0.008-0.027 s on HEAD (26) and 0.009-0.027 s on base (13); P02's hint times were 735 and 731 ms.
  - Unverified:
    - A second Provider at binary level: the active-Provider choice among several Providers, the owner edit's list with its stderr and exit-1 form, and proposals (a) and (b) are checked at S3, on the Ratatui backend and in CLI unit tests only.
    - Proposals (a) and (b), until Decide rules.
    - Effort, `/effort`, the picker's effort keys and `s`, the effort half of the relaunch, the relaunch after `s` and Ultracode: not delivered (three points above).
    - Bare `auth logout` with a future adapter whose `connect` makes a request.
    - Carried: a separate Windows account for S6 (moved to P50) and a blob moved to it, a real CryptProtectData failure, a null DPAPI buffer, a live request and print mode with a saved key, `auth login`, revocation reported by a Provider, and the other items of the Unverified lists above.
  - Integrated stays pending: integration into `main`, the Integrated line and the gate Status cells are left to the owner's Integrate phase.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-10, workflow under owner delegation, from P09's wave 9 fix round on `p09/w9-p09-stream-openai-reply` (not integrated; [ticket 23](23-stream-an-openai-reply.md) holds its checks): the build now has two Providers, Anthropic then OpenAI, and P07's rows, which are per Provider of the build, now read both.
  - `auth status` lists both, the OpenAI entry logged in with a key saved through `/login openai` (`/login managed key`) or with `OPENAI_API_KEY`, and exits 1 only when neither has access. `ryuzi auth logout openai` disconnects the OpenAI Provider with ADR 0035's line, `Successfully logged out from your OpenAI account.`, and keeps the others. P09 records these in [P09-openai-adapter.json](../clearances/P09-openai-adapter.json).
  - Reachable since this build, and P07's next cycle's: a bare `ryuzi auth logout` still follows P07's integrated rule, every Provider of the build, so it disconnects both Providers and prints two lines. ADR 0035's active Provider (with the list and exit 1 when several are connected and none is active) is not built, and it needs ADR 0036's resolver, P06's next cycle. Until then a bare logout with a configured Model, or with several Providers connected, differs from ADR 0035, and a bare logout with no Provider connected, the measured case of `auth-logout-no-credential.json`, is unruled with two Providers: both unverified. Bare `/logout` in the shell is still not built.
  - Wording left as it was, for Decide or Integrate: [P07-disconnect-one-provider.json](../clearances/P07-disconnect-one-provider.json) says 'only Anthropic in this build', and [P07-login-menu-cancel.json](../clearances/P07-login-menu-cancel.json) says 'this build offers Anthropic'; the build now offers both.
- 2026-12-10, workflow under owner delegation, from P09's second fix round on `p09/w9-p09-stream-openai-reply` (not integrated; [ticket 23](23-stream-an-openai-reply.md) holds its checks, evidence `9db65963-abb0-4be5-9070-daef782dba5a`). The independent Parity check of `acd2fb4` (evidence `4ffc8a5e-c1e3-4101-b606-01c144340172`) found that the two-line bare logout above broke this ticket's cleared `auth-logout-no-credential.json` row. So P09 built [ADR 0035](../../../docs/adr/0035-log-out-of-the-active-provider-only.md) for `ryuzi auth logout`, and the comment above no longer describes the build.
  - A bare `ryuzi auth logout` disconnects the active Provider only. That is the Provider of the Model a shell launch with the same settings and environment configures, resolved as the launch resolves it on this base (`Chat::resolve_configured`, not yet ADR 0036's resolver). It prints `Successfully logged out from your <Provider> account.`
  - With several Providers connected and none active, it disconnects nothing, lists them on stderr and exits 1. The wording is proposed in [P09-openai-adapter.json](../clearances/P09-openai-adapter.json) for this ticket's next cycle to confirm in its clearance.
  - Proposed for the cases ADR 0035 leaves open, unverified until a ruling: with one Provider connected, that Provider; with none, the build's first Provider (Anthropic). With these, the fixture's no key, environment key, seeded profile and `--json` cases keep the comparator's bytes; they matched it in the differential of `9db65963-abb0-4be5-9070-daef782dba5a`.
  - Still this ticket's next cycle: bare `/logout` in the shell, the `/logout <provider>` row's rewording, a ruling on the two proposed cases, and the switch to ADR 0036's resolver once P06's next cycle builds it.
  - For Decide or Integrate: [P07-disconnect-one-provider.json](../clearances/P07-disconnect-one-provider.json)'s 'Ryuzi logs out of every Provider of the build, one such line per Provider' is replaced by ADR 0035. Its bytes for the measured cases are unchanged.
- 2026-12-12, wave 9 fix round 1 (workflow under owner delegation), on `w9/tip`: the consolidation found that [P07-bare-logout-no-active-provider.json](../clearances/P07-bare-logout-no-active-provider.json) and [P09-openai-adapter.json](../clearances/P09-openai-adapter.json) describe bare-logout wording the merged flow replaces. Both are restated. The merged `Chat::logout_active` keeps this ticket's several-connected list and applies P09's proposals: with no Provider connected it logs out Anthropic, the build's first, so proposal (b)'s 'No provider is connected, so there is nothing to log out of.' is no longer written; and with no Active Model the configured Model's only Provider counts as active, with or without access. No ADR rules on those cases; they are open for Decide (the Delivery item above). Lane TIP-tui (evidence `53d0d221-7ba3-49c4-8961-5c946d03d137`) matched the w9 `/logout` pairs (environment key, no credential) and the P07 pseudo-console entries; the S3-only entries were not compared.
  - Lane deviation (same evidence): the P06 and P07 probe drivers, inherited from `06ec11a1` and `61fd4a94`, do not set the git egress variables. PATH held only the Windows folders, so git could not be started by name. The next round's drivers should set the guard.
- 2026-12-12, integration under owner delegation: `w9/tip` (`e04a55f`), which carries `p07/w9-p07-logout-effort-relaunch` (`db1c459`, verified at `eb6cca2`) and the [wave 9 report](../waves/w9.md), was merged into `main` with `--no-ff` as `0337d40c77f0315127c6b93f08745a56d4a18186`, without conflict; its tree equals `w9/tip`'s. The checks that the report's [Integration and gates](../waves/w9.md#integration-and-gates) section lists pass on that commit.
  - Integrated: the delivered wave 9 entries, as the `Integrated:` line above lists them. Evidence: P07's parity check `61fd4a94-43ca-4f0d-9dcc-ad70d642efeb` at `eb6cca2` (matched; Standards and Spec approved); lane TIP-tui `53d0d221-7ba3-49c4-8961-5c946d03d137` at `4443b2d` (P07's pseudo-console pairs with the two differences `61fd4a94` already has, and the w9 /logout pairs, match) and `4b34a15c-e023-49d6-a847-70c41febc9f7` at `52abc6b` (the relaunch pairs and the restated `P07-bare-logout-no-active-provider.json`). Fix round 2 cannot reach P07's cases (`9bcb0f54-d8c0-43ca-98ea-5846c5e90da3`). `P07-bare-logout-no-active-provider` is an S3 entry with no pseudo-console counterpart, checked by its tests.
  - Not delivered and pending: entry 7's effort half and the relaunch after `s` (plan entries 3 and 4), which have no clearance and were not compared, and Ultracode; open decision D46 in the [delivery map](../../../plans/README.md) carries their source question. The proposed bare-logout rules and the list's wording wait on D45, which also carries the glossary's 'Active provider' entry.
  - Carried, not changed here (wave 9 report, Integrate item 4): `P07-disconnect-one-provider.json`'s rule that a bare `auth logout` logs out of every Provider, which ADR 0035 replaces, and its 'only Anthropic in this build', and `P07-login-menu-cancel.json`'s 'this build offers Anthropic'. The build now offers Anthropic and OpenAI; their measured bytes are unchanged. They are left for P07's next cycle.

- 2026-12-15, The recorded effort panel for `/effort` is built: bare `/effort` draws a Faster to Smarter scale for the active model's supported levels, with a marker for the selected level, Left and Right clamped at the ends, and extra height for the token warning at Max; Enter uses `Conversation::effort` and the existing receipt to set the effort for this Session only, and Esc and Ctrl+C close without applying the provisional choice. `fixtures/selection/effort-command-120x40.json` (evidence `e9325cf3-6717-42a5-8ebe-851cb6f939f2`) covers the clamps, Max expansion and shrinkage, Esc, Enter at High and Max, reopening and `/effort auto`. `fixtures/selection/effort-levels-and-ultracode-120x40.json` (evidence `6fb4c80b-3339-4239-bbba-d423e2e38fd7`) supplies the Max, Tab, `s` and Esc inputs. `fixtures/selection/effort-save-unsupported-level-120x40.json` (evidence `6fb4c80b-3339-4239-bbba-d423e2e38fd7`) supplies an absent xhigh and retained High case. Declared difference: Ryuzi centers the scale without the Ultracode column, omits its Tab hint and the `s`, save and saved-receipt text, and draws `←/→ to adjust · Enter to use this session only · Esc to cancel`. The panel omits unsupported effort levels and leaves the argument form of `/effort` as it was. Ctrl+C retains its pre-existing close action, which has test coverage. The comparator’s Ctrl+C behavior is unmeasured. Recorded unverified: live comparator, Windows Terminal and other screen sizes are outside the replay. The panel walk expects the new effort heading and footer from the command fixture’s `panel.rows[32]` and `panel.atMax[39]`, with Ryuzi's session-only hint. Measured, not built. The comparator's Tab toggles Ultracode, `s` applies a level to the Session, and Enter below Max ordinarily saves the level per model, with Max and the recorded Ultracode toggle cases using session-only behavior (the command and Ultracode fixtures cited above). The comparator can save and show xhigh in the Effort panel for a model whose request still uses High (the unsupported-level fixture cited above).

- 2026-12-15, Bare `/model` is built: it opens Select model in both renderers from the shell's in-memory catalog and known selectors, marks the active model, wraps Up and Down, and adjusts a supported effort with Left and Right, including the bounds and Max warning. Opening and moving in the picker read no file and send no request. Enter hands the selector through `Conversation::pick_model` to `Conversation::model` for the existing model-selection path. That path gives the receipt, saves the selected model as the default for new Sessions and asks for consent before Session content goes to another Provider. A chosen effort goes through `Conversation::effort` once the chosen model is active, and refusing the tested Provider switch keeps the previous model and effort; Esc discards the provisional selection and effort and prints the kept-model receipt; a completed picker command and result are journaled using the existing record type and omitted from requests under ADR 0013. Eight fixtures cover empty and populated Sessions, cold selection, effort adjustment and reopening, the session-only variants and the startup notice. The fixtures and their evidence are `fixtures/selection/model-picker-cold-cache-120x40.json` (evidence `082dfa90-0a76-4449-8d9b-5dabbfafa977`), `fixtures/selection/model-picker-effort-120x40.json` (evidence `724fb162-03ae-4292-8fa0-0d299f6eeaab`), `fixtures/selection/model-picker-effort-nondefault-120x40.json` (evidence `7a76ee6a-61e9-414c-a63c-a6eaaf885ce5`), `fixtures/selection/model-picker-empty-120x40.json` (evidence `b385672f-451e-4b8a-8dec-211c9d3b404d`), `fixtures/selection/model-picker-populated-120x40.json` (evidence `d78c4f44-1573-4b10-8db9-bb99d01f587f`), `fixtures/selection/model-picker-save-during-startup-notice-120x40.json` (evidence `a0d7cb95-16b1-4243-ac95-f162c9e8a72b`), `fixtures/selection/model-picker-session-only-120x40.json` (evidence `9858189d-eb93-4818-a7f3-99b03b2be7ce`), `fixtures/selection/model-picker-session-only-effort-120x40.json` (evidence `fe86b1fd-80b9-41d6-a477-9bdf518b4fe3`). Decided: the default-for-new-Sessions notice and the Max effort warning keep their recorded wording under ADR 0025 because they are terminal rows. Declared difference: the picker uses Ryuzi's model names with Provider names in the description column, and omits the comparator's model descriptions, prices, cache state and usage notes because the shell has no values for them. Recorded pre-existing difference: the typed `/model <name>` form writes no command record. Recorded: the `s` scope key is absent; picker effort is session-only and is absent from the saved default; Alt+P is absent; Ctrl+C has no model-picker action (unmeasured). Recorded unverified: actual cache expiry, live Providers and Windows Terminal itself are outside the replay. The panel walk that closes `/help`, `/model` and `/effort` in turn with Esc pins the empty focused composer and the manual-mode footer from `fixtures/authorization/mode-cycle-no-auto-120x40.json` (evidence `81f3d67c-a5e3-4ae9-b135-2772a82f89fb`). Measured, not built. The comparator’s `s` applies the focused model with its chosen effort for the current Session and leaves settings untouched (the two session-only picker fixtures cited above). On the comparator, saving a model with High makes the level visible on relaunch and puts it in the relaunch’s request (`fixtures/selection/relaunch-after-model-effort-save-120x40.json` (evidence `0da9f51c-5687-4a1f-8d67-3f01ca65c1a4`)). For `/model`, the comparator’s transient Session file moves to `waiting` with `waitingFor: "dialog open"` and returns to `idle` at the closing Esc. ADR 0015 excludes the transient file from the persistent-file comparison (`fixtures/discovery/panel-and-clear-status-timing-120x40.json` (evidence `c3ff8ec3-55f6-42c6-908e-29faab9a00b8`)).

- 2026-12-16, The composer's first frame posts the active effort mark, its level and ` · /effort` for ten seconds, including a resumed launch and the classic renderer. The session choice, saved effort or listing default supplies the level, and a Model without available levels or a known level posts no notice. Menu rows and `No commands match` cover the notice until the composer returns within the window, and an unknown command leaves it active. A replacing panel such as `/help` or `/usage` or the Ctrl+O detailed transcript ends it, and opening `/mcp` clears it. Saving effort can post a fresh ten-second notice using the same formatting. Opening the fullscreen `/resume` picker clears the notice before the composer returns. `esc again to clear` and editor hints can preempt an active notice and restart its ten seconds after the hint ends. The notice is drawn as composer state and is not written to the journal or sent with the prompt. On relaunch with a saved effort, the notice posts the saved level. In the picker recording, saving High posts `● high · /effort` for about ten seconds and closing with Escape leaves the notice row blank. Rests on `fixtures/discovery/slash-menu-120x40.json` `timedEffects.effortNotice` (evidence `09b62de4-c66a-4917-8174-ffe4f648ad99`), `fixtures/selection/model-picker-save-during-startup-notice-120x40.json` save and close (evidence `a0d7cb95-16b1-4243-ac95-f162c9e8a72b`), `fixtures/terminal/model-origin-display.json` local wins and project wins (evidence `f5ede7c0-32b8-426b-91ee-f703951bfcf0`), `fixtures/selection/launch-model-flag-120x40.json` full ID and alias (evidence `f4e0d346-6809-49f6-a4a3-de69debb4a69`), `fixtures/selection/env-model-120x40.json` cases (evidence `df24dfe1-abb2-43dd-90ec-a7bc750fc4a0`), `fixtures/selection/relaunch-after-model-effort-save-120x40.json` both launches (evidence `0da9f51c-5687-4a1f-8d67-3f01ca65c1a4`), `fixtures/selection/model-picker-effort-nondefault-120x40.json` steps (evidence `7a76ee6a-61e9-414c-a63c-a6eaaf885ce5`), and `fixtures/sessions/resume-picker-and-continue-120x40.json` launch 6 and `timedEffects` (evidence `40ec6394-bef9-4e9b-9ad2-7253ef005182`). Ryuzi applies no special rule to the blank row after a denied AskUserQuestion in `fixtures/authorization/ask-user-question-invalid-and-modes-120x40.json` `s6-dontask` (evidence `57ad5dcb-2a87-48d1-a91d-622bc1302030`). The editor-hint refresh and narrow classic behavior remain unmeasured here (`fixtures/terminal/composer-narrow-classic.json` coverage, evidence `8dcd4cb0-a2b3-4c4d-af68-d4b5bef45773`). Measured on the comparator: `fixtures/selection/model-picker-digit-choices-120x40.json` cases digits 1–5 and expected (evidence `39edc284-d458-49d1-9e86-7951e60131de`) record digits 1 through 5 choosing their numbered entries and closing the picker without confirmation or a request; Default left the user model key absent, the other four choices wrote their selected aliases, and all five left the Workspace settings files absent. The `/login` case of `fixtures/sessions/command-only-exits-120x40.json` (evidence `d9eba005-89a7-4135-9c10-2fb298e5d0bc`) shows a login menu of three methods with the first focused and then exits without a request; Ryuzi's replay reaches different behavior there. Ryuzi's picker does not choose entries on digits.
- 2026-12-16, built ([ADR 0061](../../../docs/adr/0061-open-provider-access-and-model-selection-from-two-commands.md)): one Provider's accounts are listed in the Provider panel with use (Enter saves the Provider default, `s` is this Session only), rename, removal behind a question with Keep focused, and a connection check without inference; `/logout` keeps ADR 0035. `/account` is removed from the shell; `ryuzi auth accounts|use|rename|move|logout` are unchanged.
