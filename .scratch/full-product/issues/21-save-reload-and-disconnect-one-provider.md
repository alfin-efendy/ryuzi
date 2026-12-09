# P07: Save, reload and disconnect one Provider

ID: P07

Status: ready-for-agent

Milestone: M2

Families: F04

Seams: S3, S6

Requires gates: D0, M1

Predecessors: P06

Clearance: recorded

Integrated: 219958a52c8e7c2fbb5ae152d305de3462b49396 for the seven cleared entries: an API key saved per Provider with current-user DPAPI, reloaded after a restart and reported by `auth status`; a DPAPI failure as an error; environment credentials never saved, after the approval prompt; the /login menu and its cancel; the saved Model across a relaunch, narrowed to the Model and the saved credential; disconnecting one Provider; and history kept after access loss. Entry 7's effort half and the relaunch after `s`, the S6 proof in a separate Windows profile, and every other entry: pending.

Blocked by: [Milestone entry](../../../plans/README.md); [P06: Prove provider routing and consent offline](../../multi-provider-chat/issues/01-offline-provider-routing.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). P06 passed at bda50d0 and this branch builds on it; its integration is pending. Per entry: save, reload and `auth status` ([P07](../clearances/P07.json)), DPAPI failure ([P07-dpapi-failure](../clearances/P07-dpapi-failure.json)), environment key approval ([P07-environment-key-approval](../clearances/P07-environment-key-approval.json)), disconnect and `auth logout` ([P07-disconnect-one-provider](../clearances/P07-disconnect-one-provider.json)), the `/login` menu ([P07-login-menu-cancel](../clearances/P07-login-menu-cancel.json)), access loss ([P07-access-loss-keeps-history](../clearances/P07-access-loss-keeps-history.json)) and the saved Model at relaunch ([P07-saved-model-relaunch](../clearances/P07-saved-model-relaunch.json)) are cleared on their own contracts; the effort half of the relaunch and the relaunch after `s` still wait on the `/model` picker (P12), Ryuzi's effort levels and the per-Provider default and session-scope decision.

## Delivery

- [ ] With a test secret in a disposable Windows profile, restart and inspect access status. DPAPI failure is an error; environment-only credentials are never saved. Removing one Provider leaves the other untouched.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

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
      - At 120 columns the comparator's /effort results wrap at 115 cells: `fixtures/selection/effort-command-120x40.json` rows 14-15, 24 and 27-28, and `effort-levels-and-ultracode-120x40.json` rows 11-12 (evidence `e9325cf3-6717-42a5-8ebe-851cb6f939f2`).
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
