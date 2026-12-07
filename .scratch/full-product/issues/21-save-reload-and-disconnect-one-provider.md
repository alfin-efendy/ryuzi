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
