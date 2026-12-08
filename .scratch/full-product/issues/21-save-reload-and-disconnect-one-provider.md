# P07: Save, reload and disconnect one Provider

ID: P07

Status: ready-for-agent

Milestone: M2

Families: F04

Seams: S3, S6

Requires gates: D0, M1

Predecessors: P06

Clearance: recorded

Integrated: pending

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
