# P02: Open a trusted or restricted workspace

ID: P02

Status: ready-for-agent

Milestone: M1

Families: F02, F09

Seams: S1, S2, S4

Requires gates: D0

Predecessors: P01

Clearance: recorded

Integrated: pending

Blocked by: none for the recorded entries: [the Ratatui shell at 120x40](../clearances/P02.json), [the trust dialog at 120x40](../clearances/P02-trust-dialog-120x40.json), [the trust dialog at 80x24](../clearances/P02-trust-dialog-80x24.json), [declining trust](../clearances/P02-trust-decline.json), [trust across two workspaces](../clearances/P02-trust-two-workspaces.json) and [the invalid project settings dialog](../clearances/P02-invalid-project-settings.json), each under seeded onboarding. Every other entry requires its own scoped cycle: the model origin display (its notice row and Ctrl+O view), fresh-profile onboarding and the reachability check, print-mode untrusted values, the command panels and the Fix path. The composer rows that depend on an Active Model or a model's capabilities (the header's model and billing labels, the auto-mode notice, the effort indicator and the mode footer) wait for M2 provider access and selection and M4 permission modes.

## Delivery

- [ ] Launch in two workspaces with conflicting settings. Show the effective origin, applicable first-run/trust prompt and safe failure for invalid input; no cross-project grant.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P01](16-query-the-native-cli.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-07, workflow under owner delegation: the six recorded entries pass the eight tests in `tests/terminal_shell.rs` on `p02/w4-ratatui-shell-and-trust`. They cover the Ratatui shell at 120x40, the trust dialog at 120x40 and at 80x24, declining trust under cmd.exe, trust across two workspaces and the invalid project settings dialog. Seven of the tests run in the pseudo-console lane, which is ignored in the default run because it builds and runs `tools/conpty-capture`. The delivery boxes stay unchecked because the model origin entry is not delivered. This is not integration.
  - Commits: `1cdff1ec792378cf2ababd88a2d8859c3007565e` (clearance), `a09f5de7ce19dda4ba49b4bb1b135c924b4db864` and `635dc69dacca78594d2c0a2f23be8e921d8e38e6` (failing tests and the negative paths that stay unsupported), `f96a294e6094839d02c893068d5eb87f5130cb0c` (implementation), `660ea6bec650c12bb5d410144b5b14e9fe975dd2` (failing test for the blank row the differential found below a decline with status 1), `785759d7a01f4df96621e42248ccc366c5ee9d2b` (its fix) and `0ae857ba9cd6e1a9feb103575d91ad836f86d584` (a move with no behavior change). The branch starts at `main` `03a8f84bef79afd7177511940045284e5156c9f9`.
  - Test first: the six positive tests failed against the stub at `a09f5de`, each at its first required wait (no dialog or composer appeared). The two negative tests (no arguments in a pipe, a profile without onboarding) passed before and after. The decline test amended at `660ea6b` failed against `f96a294` because no blank row was left below the cursor (0, expected 1). All eight pass at `0ae857b`.
  - Checks at `0ae857b`: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass: 25 unit tests, 14 pipe tests and 1 shell test pass, and the 9 pseudo-console tests are ignored. `cargo test --locked -- --include-ignored` also passes, all 49 including both pseudo-console lanes, with the test root outside the home directory. `tools/` is unchanged from `main`.
  - Differential, evidence `3333c27d-c5c3-4eb1-b16c-5148394a8e59`. Both sides ran from fresh probe roots with a scrubbed environment, seeded onboarding, `NO_COLOR` and a refusing loopback logger as proxy and base URL. The cases were the first-run 120x40 accept and composer, the dialog with a project `env` object, the 80x24 long path, four declines under cmd.exe after 45 lines, the two sibling workspaces and the three exits of the settings dialog. Run 3 added the expiry of the Ctrl+C hint in the composer and in the dialog.
    - Compared for every step, after the ADR 0001 substitutions: screen rows, buffer, modes, visible cursor, title, styled cells, exit status and the main-screen transcript.
    - Run 1 matched 11 of 13 launches. Enter on 'No, exit' and Ctrl+C twice leave one blank row below the cursor on the comparator, which Ryuzi then matched.
    - Runs 2 and 3 matched every launch (13 and 15).
    - File effects: Ryuzi changed a file only when trust was accepted, and then only `.ryuzi.json`, which gained that one workspace. Declines, exits, Continue and relaunches changed nothing, and the invalid settings file kept its name and size. The comparator's private profile files are outside the contract (ADR 0015).
    - The proxy logger saw no connection, the comparator hash was unchanged before the first and after the last probe, and the Credential Manager target names were unchanged.
    - One helper experiment on the console host's mouse mode forwarding ran its child through the Windows Python install manager alias. With the probe's application data directories, that alias downloaded Python from python.org and registered it under `HKEY_CURRENT_USER\Software\Python\PythonCore\3.15`. The registration pointed only into the probe directory and was removed afterwards. Neither product made that traffic.
  - Unverified:
    - the model origin display (not cleared);
    - the composer rows that depend on an Active Model: the header's model and billing labels, the auto-mode notice, the effort indicator and the mode footer, which were excluded from the comparison;
    - the logo cells, which are Ryuzi's own;
    - the Security guide hyperlink and every color, since all runs used `NO_COLOR`;
    - trust inherited from an ancestor directory;
    - schema errors, as opposed to JSON syntax errors;
    - an invalid settings file in an untrusted workspace, and Ctrl+C in the settings dialog;
    - Windows Terminal and other hosts, resize, and typing in the composer;
    - composer header truncation at other widths;
    - fresh-profile onboarding, print-mode untrusted values, the command panels and the Fix path, which are out of scope.
  - Integrated: pending until the owner integrates the branch.
