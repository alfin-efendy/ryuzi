# P02: Open a trusted or restricted workspace

ID: P02

Status: ready-for-agent

Milestone: M1

Families: F02, F09

Seams: S1, S2, S4

Requires gates: D0

Predecessors: P01

Clearance: recorded

Integrated: 1dcc292f037a8e782a179bba8cf8385d2d809551 for the M1 scope under [ADR 0018](../../../docs/adr/0018-show-the-model-origin-with-the-active-model.md): entries 1–6 (the Ratatui shell at 120x40, the trust dialog at 120x40 and 80x24, declining trust, trust across two workspaces and the invalid project settings dialog), the trust record's write, and trust inherited in a child folder, a repository subfolder and the home directory; and for print-mode trust and project values before trust as narrowed, with [ADR 0006](../../../docs/adr/0006-ignore-untrusted-routing-settings-in-print-mode.md)'s withheld destination and credential keys a deliberate difference. ca04280312e0e9f245c0473e0000f9f914b0beb1 for the five wave 6 follow-ups: two trust grants whose re-read and rename interleave, the root of the unit-test helper `Scratch` (test infrastructure), control characters in `ANTHROPIC_CUSTOM_HEADERS` values in print mode with text output, and `P02-print-trust.json`'s nine headers, P05 predecessor and four points backed by C09's wave 6 fixtures. The project `model` setting in print mode is P05's cycle 3 entry ([ticket 20](20-read-and-emit-a-single-print-result.md)), integrated by the same merge. Entry 7 (the model origin display, moved to M2 and P06), the print-mode tool loop (M4) and every other entry: pending.

Blocked by: none for the recorded entries: [the Ratatui shell at 120x40](../clearances/P02.json), [the trust dialog at 120x40](../clearances/P02-trust-dialog-120x40.json), [the trust dialog at 80x24](../clearances/P02-trust-dialog-80x24.json), [declining trust](../clearances/P02-trust-decline.json), [trust across two workspaces](../clearances/P02-trust-two-workspaces.json), [the invalid project settings dialog](../clearances/P02-invalid-project-settings.json), [the trust record's write](../clearances/P02-trust-write.json), [trust in a child folder](../clearances/P02-trust-child-folder.json) and [trust in a repository subfolder and the home directory](../clearances/P02-trust-git-subfolder-and-home.json), each under seeded onboarding, and [print-mode trust and project values before trust](../clearances/P02-print-trust.json) with a configured model ([ADR 0020](../../../docs/adr/0020-require-a-configured-model-in-print-mode.md)), its parent-folder, env-over-process and text-only-notice points now backed by C09's wave 6 fixtures. Wave 6 follow-ups, each scoped to its own entry: [two trust grants whose re-read and rename interleave](../clearances/P02-trust-write-interleaving.json), at 120x40 on conhost and in the profile file; [the root of the unit-test helper `Scratch`](../clearances/P02-unit-test-root.json); and [control characters in `ANTHROPIC_CUSTOM_HEADERS` values](../clearances/P02-custom-header-control-characters.json) in print mode with text output. The model origin display is not a P02 entry for M1: [ADR 0018](../../../docs/adr/0018-show-the-model-origin-with-the-active-model.md) moves it to M2, where P06 delivers it with the Active Model. The trust dialog draws "Security guide" without a link ([ADR 0023](../../../docs/adr/0023-security-guide-without-a-link.md)), and a launch leaves at most an empty `ryuzi/` in the temporary directory ([ADR 0019](../../../docs/adr/0019-leave-at-most-an-empty-ryuzi-temporary-directory.md)). Every other entry requires its own scoped cycle: fresh-profile onboarding ([ADR 0021](../../../docs/adr/0021-no-start-up-reachability-check.md)), settings schema errors, the command panels and the Fix path, and in print mode the tool loop (M4) and a model setting (a P05 cycle under ADR 0020). The composer rows that depend on an Active Model or a model's capabilities (the header's model and billing labels, the auto-mode notice, the effort indicator and the mode footer) wait for M2 provider access and selection and M4 permission modes.

## Delivery

- [x] M1 scope ([ADR 0018](../../../docs/adr/0018-show-the-model-origin-with-the-active-model.md)), which completes P02 for M1:
  - entries 1–6: the Ratatui shell at 120x40, the trust dialog at 120x40 and 80x24, declining trust, trust across two workspaces with no cross-project grant, and the safe failure of the invalid project settings dialog;
  - trust inherited from an accepted folder or repository root, as [trust in a child folder](../../../fixtures/terminal/trust-child-folder.json) and [trust in a repository subfolder and the home directory](../../../fixtures/terminal/trust-git-subfolder-and-home.json) record it.
- [x] Compare the M1 scope and its negative paths at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- Moved to M2 by ADR 0018 (D16): entry 7, the model origin display (the effective model on header row 2, the origin notice and the Ctrl+O view, [model origin display](../../../fixtures/terminal/model-origin-display.json)). [P06](../../multi-provider-chat/issues/01-offline-provider-routing.md) delivers it with the Active Model.
- Later P02 entries, each in its own scoped cycle and not part of the M1 scope: fresh-profile onboarding, without the comparator's start-up reachability check ([ADR 0021](../../../docs/adr/0021-no-start-up-reachability-check.md)); print-mode project values before trust ([ADR 0006](../../../docs/adr/0006-ignore-untrusted-routing-settings-in-print-mode.md)); and settings schema errors. The trust dialog's "Security guide" is drawn without a link ([ADR 0023](../../../docs/adr/0023-security-guide-without-a-link.md)), and the temporary directory follows [ADR 0019](../../../docs/adr/0019-leave-at-most-an-empty-ryuzi-temporary-directory.md).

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
- 2026-12-07, workflow under owner delegation: fix round after the independent parity check (evidence `56d6b076-c47e-488b-bb18-b3d9cb3ee4e3`). That check found three differences on keys inside this cycle and measured the undelivered model origin entry.
  - Focus wrap: on the comparator, Up on the first choice of the trust dialog or the settings dialog focuses the last choice, and Down on the last focuses the first. Ryuzi stopped at the ends. Fixed in `49a54452b48d81d4d98dcc680c908dcb1e1fed28`.
  - Ctrl+C twice in the settings dialog: the comparator erases the dialog before it exits 1, while Ryuzi left the dialog and its hint footer on screen. Fixed in `137b61017bc446682dedd0236c0b781d5f501494`. This round also measured the dialog below shell output (cmd.exe after 45 lines): the comparator erases only the dialog and keeps the shell lines, and Ryuzi now does the same.
  - Model origin display: still not delivered, and its clearance stays pending, as Blocked by says. The parity check found on the comparator the effective model on header row 2, the row '1 more notice hidden (ctrl+o to expand)' when the project file supplies the model, and a Ctrl+O view naming the model and its file. Ryuzi shows none of these. They need an Active Model, so they wait for M2 (P06, P07) and M4.
  - Test first: `19ff83e3fe839520796e093324e420f4e1b87a35` extended `trust_dialog_at_120x40_trusts_this_workspace_only` with Up on 'No, exit' and Down on 'Yes, I trust this folder'. It also extended `invalid_project_settings_dialog_exit_escape_and_continue` with Up on option 1, Down on option 3 and Ctrl+C twice. Against `b75d21e`, both failed at the first wrap step. After the wrap fix, the settings test failed because the erased screen still held the dialog (row 1 held the rule); it passes since `137b610`. `a44466c2a13eb9757a4b95cbe36a4f5d08a865ef` added a launch under cmd.exe to the settings test. It passed when added, because the erase fix already covered it.
  - Clearances: `P02-trust-dialog-120x40.json` and `P02-invalid-project-settings.json` now name Up and Down in their entries and state the focus wrap and, for the settings dialog, the Ctrl+C path. They cite both evidence IDs, because the fixtures do not record these.
  - Checks at `a44466c`: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (40 pass, 9 pseudo-console tests ignored) and `cargo test --locked -- --include-ignored` (all 49 pass, with the test root under the probe root and the proxy at the node's assigned loopback port). `tools/` is unchanged from `main`.
  - Differential, evidence `e80112a8-9148-49fe-986d-415a1d29a895`. It reused the parity check's driver and comparison with Ryuzi built at `137b610`, and ran the same cases twice plus the new cmd.exe settings case.
    - The four fixed paths match in both runs: both focus wraps, Ctrl+C twice at the top of the screen, and Ctrl+C twice below shell output.
    - Every other launch also matches, except two timing cases. `timed-edges/02` differs only in a snapshot taken while the comparator was still exiting. In `edges/02`, Esc lands 786-798 ms after the second Ctrl+C, and the two products leave different footers, for the reason below.
    - Three more runs placed Esc at 529-861 ms after Ctrl+C:
      - Up to about 700 ms, both keep the hint footer.
      - At 775-784 ms, the comparator has restored the footer while Ryuzi still shows the hint.
      - From 827 ms, both show the restored footer.
    - The cause is latency, not the window. The comparator exits 74-90 ms after Esc but about 35 ms after Enter, because its input reader holds a lone ESC on an incomplete-escape timer. Ryuzi exits 10-14 ms after either key. The hint window itself matches (808-817 ms on both sides).
    - Hygiene: the logger saw no connection, the comparator hash and the Credential Manager target names were unchanged, and only the host name was redacted, in comparator profile files.
  - Unverified:
    - everything in the previous comment's list, except Ctrl+C in the settings dialog, which is now measured and tested;
    - the model origin display, which stays out of this cycle;
    - Esc latency: Esc in roughly the last 50-100 ms of the Ctrl+C hint window leaves the restored footer on the comparator but the hint on Ryuzi. This is key-input timing, which P02.json leaves uncompared; it belongs with key handling (P03, C02) and is not characterized.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, workflow under owner delegation: second fix round, after the third parity check (evidence `fc89e426-c7b0-452d-8aa7-141fcf5a6da8`). That check matched the six recorded entries in both runs. It reported the model origin display as a mismatch because it is not delivered, and it noted a temporary-directory difference that it did not count.
  - Model origin display: narrowed, not claimed. The Delivery list now states this cycle's scope. `P02.json` and `P02-trust-two-workspaces.json` name the entry as uncleared and undelivered. It cannot be delivered in M1 for these reasons:
    - Ryuzi has no Active Model before M2. ADR 0001 takes model IDs from provider catalogs and fails an ambiguous bare ID without dispatch, so a bare `model` in a settings file names no destination yet.
    - The billing label needs provider access (M2), and the mode footer needs permission modes (M4).
    - The fixture marks the catalog labels as undecided identity.
  - Temporary directory: on the first launch in each profile, the comparator left an empty `claude/` in TEMP. Ryuzi left TEMP empty, and the clearances said it stays unchanged. The fixtures record `added claude/` (first-run, trust-decline and the invalid settings dialog), and ADR 0015 compares the file state after exit, so this was an unrecorded difference.
    - Ryuzi now creates an empty `ryuzi/` there when the shell starts: the comparator's directory under Ryuzi's name. P05's clearances read ADR 0015 with ADR 0004's naming the same way.
    - A launch that stays unsupported (a pipe, or a profile without onboarding) still creates nothing.
  - Test first: `5982de3dff17020a2712b469ea4b809cf9f47111` made the six positive shell tests expect exactly `ryuzi` in the temporary directory, and the piped negative test expect it empty. Against `64c7dea`, the six failed at that assertion (`left: []`, `right: ["ryuzi"]`), and the two negative tests passed. All eight pass at `81329b14c15a00a2acbfbcb85ebd85c5e008b9d6`, the fix.
  - Clearances: `P02.json` now states the temporary directory and the uncleared model origin entry. `P02-trust-decline.json`, `P02-invalid-project-settings.json`, `P02-trust-two-workspaces.json`, `P02-trust-dialog-120x40.json` and `P02-trust-dialog-80x24.json` now state the temporary directory. No fixture was changed.
  - Checks at `81329b1`: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (40 pass, 9 pseudo-console tests ignored) and `cargo test --locked -- --include-ignored` (all 49 pass). The test root was under the probe root, and the refusing proxy was at the node's assigned loopback port. `tools/` is unchanged from `main`.
  - Differential, evidence `2553f803-f740-4ff0-99d4-d95795ecf187`. It used the parity check's driver and comparison, with two changes. The probe root is fresh, and the temporary directory is now compared: `claude/` counts as `ryuzi/`, and the transient file-watch probe is left out (ADR 0015).
    - Each of two runs covered 21 launch pairs: the shell, the hint expiry, the trust dialog with the env row, 80x24, four declines under cmd.exe, two workspaces, and the settings dialog at 136, 116 and 117 characters and under cmd.exe.
    - Every pair matched with 0 differences in both runs.
    - In all 20 case directories, the first launch left exactly `claude/` on the comparator and `ryuzi/` on Ryuzi, and later launches changed nothing.
    - The Ctrl+C hint disappeared 806-814 ms after the press on the comparator and 806-809 ms on Ryuzi.
    - The model origin cases were not re-run, because nothing changed for them.
    - Hygiene: the logger accepted no connection. The comparator hash and the Credential Manager target names were unchanged (41 names). Only the host name was redacted, in 70 copies of comparator profile files.
  - Unverified:
    - everything in the previous comment's list;
    - the model origin display, not cleared or delivered;
    - the temporary directory's location: Ryuzi takes it from the standard library, which on Windows prefers TMP to TEMP, while a Node-style lookup prefers TEMP. Every run set both to the same directory, and `RYUZI_TMPDIR` (ADR 0004) is not read yet;
    - Esc latency, as above.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, workflow under owner delegation: record of wave 4's independent parity check, which the previous round did not record. That check (evidence `08de7ec7-fd9d-4339-90b3-f176ddf26297`) verified `p02/w4-ratatui-shell-and-trust` at `cff88acaafb0d98b8e00eab44691117461c70835` with its own driver, comparison and cases.
  - Entries 1–6 matched with 0 differences in both runs (26 of 26 launch pairs per run, beyond-fixture cases included). The model origin display differed, as an undelivered entry; ADR 0018 has since moved it to M2.
  - Outside the profile, the first launch in each profile added one empty temporary directory on both sides (`claude/` and `ryuzi/`) and nothing else. The Ctrl+C hint was gone after 735 ms on the comparator and 733 ms on Ryuzi in run 1, and after 736 ms and 743 ms in run 2.
  - At `cff88ac`, 40 tests passed with 9 ignored, and all 49 passed with the ignored lanes. The comparator hash and the 41 Credential Manager target names were unchanged, and only the host name was redacted.
  - The implementation commits `f96a294e6094839d02c893068d5eb87f5130cb0c` and `81329b14c15a00a2acbfbcb85ebd85c5e008b9d6` now carry git notes that cite this check and the implementer's differentials `3333c27d-c5c3-4eb1-b16c-5148394a8e59`, `e80112a8-9148-49fe-986d-415a1d29a895` and `2553f803-f740-4ff0-99d4-d95795ecf187`. The comments above no longer name the machine's probe root.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, workflow under owner delegation: wave 5 on `p02/w5-p02-merge-main-and-trust-inheritance`. `main` (`60fc892c984ea1796e2a6677ca8bb3496e6e7a41`) was merged into `cff88ac` at `72fbec01a60412f8fb1bb25f8c2eec4249a3c674`, entries 1–6 were verified again, and four entries were delivered: the trust record's write, trust in a child folder, trust in a repository subfolder and the home directory, and print-mode trust and project values before trust. The Delivery boxes stay unchecked. The print entry is the scoped cycle the Delivery list names under ADR 0006, narrowed as below.
  - Merge: nine conflicts with P01's and P05's integrated work. `Cargo.toml` regained its final newline, and this ticket keeps `main`'s Delivery split (ADR 0018).
  - `95ddb2d94f5d18a9455fc3eb35298bff336bfaee` keeps one temporary-directory helper, in `src/adapters/output/temporary.rs`, for the shell and print mode (ADR 0019). The same 72 tests passed with the ignored lanes before it (at the merge) and after it.
  - `7327b194f00cc648ee1fc81190c592382d9e03ca`: P01's `fresh_root` and P02's default test root now fail instead of falling back to a drive root or the home directory. Run with TEMP and TMP in the home directory and `RYUZI_TEST_ROOT` unset, `cli_version` failed at the first fresh directory and created nothing.
  - Trust record's write ([clearance](../clearances/P02-trust-write.json)):
    - Test first: `e3ff41da983776c9aba7e87795da6fb4c5029c3a` added four profile tests, which failed against `7327b19`. A grant written since launch was lost. An interrupted write left a truncated file. The rewrite reordered the keys. A failed write did not name the file.
    - The fix, `c9cfc9fd790f33c31721eee410da682295028b4d`, re-reads `.ryuzi.json` when trust is granted and replaces the file atomically through a temporary file in the same directory. It keeps unrelated keys in their order (`serde_json`'s `preserve_order`) and names the file in the error.
  - Child folder, repository subfolder and home directory ([child folder](../clearances/P02-trust-child-folder.json), [repository subfolder and home](../clearances/P02-trust-git-subfolder-and-home.json); clearances `5cdc20820e29b819e8f0e5d57c1ea818bc5d11ac`):
    - Test first: `f9d2337a36cad8ad4a5da50ded2723896ad12f9b` added three pseudo-console tests, which failed against `5cdc208`:
      - the child of an accepted folder showed the dialog;
      - in `repo\sub`, row 13 held ' ❯ No, exit' instead of ' This folder is part of the repository at:';
      - in the home directory, row 9 lacked ' This is your home folder, so Yes lasts for this session only.'
    - The fix, `a729988f442ebba1027d5dee708e871760a8862c`, adds the trust root to the domain:
      - Outside a repository, a record for the folder or any of its ancestors trusts it.
      - In a repository (the nearest ancestor with a `.git` directory), only the root's record counts, and accepting records the root. The subfolder's dialog adds the repository rows, and Yes reads 'Yes, I trust this folder and its repository'.
      - In the home directory, the dialog asks each session, and accepting records nothing. The composer then shows the absolute home path.
  - Print mode ([clearance](../clearances/P02-print-trust.json)):
    - Test first: `b80cf18aa14ee13ed1b55b0a4af6ab4e7d8eadef` added three print tests, which failed against `a729988` because stderr was empty where they expect the allow-rule and env lines.
    - The fix, `9a46c09c115a7dcefe69328ca4069dfc2001a5ae`. Trust comes from one record: the repository root's, or else the workspace's own, home included. A parent folder's record does not count in print mode, as on the comparator. Project `env` applies before trust and wins over the process environment. An untrusted workspace's `permissions.allow` entries are ignored with the comparator's line, whose remedy names that record and Ryuzi's state file. Its destination and credential keys (`*_BASE_URL`, `*_API_KEY`, `*_TOKEN`, AWS keys, `*_CREDENTIALS`, `*_PROXY`) are withheld, with Ryuzi's one-line notice (ADR 0006). `ANTHROPIC_CUSTOM_HEADERS` is sent.
    - Narrowed out and pending: the tool loop the fixtures' Bash turn needs (M4), and a project model setting (a P05 cycle under ADR 0020).
  - Clearances:
    - The six wave-4 clearances cite ADR 0019 and `temporary.rs`, and `repository.rs` where trust passes through it.
    - `P02-trust-dialog-120x40.json` cites ADR 0023 for the unlinked "Security guide".
    - `P02.json` cites ADR 0018 for the model origin entry.
    - `P02-trust-two-workspaces.json` points to the new trust entries.
  - Checks at `9a46c09`, with TEMP, TMP and `RYUZI_TEST_ROOT` under the probe root and the refusing proxy at the node's assigned loopback port:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes 82 tests, with 14 ignored.
    - `cargo test --locked -- --include-ignored` passes all 96. That includes P01's `cli_root` (16), `cli_version` (1) and `terminal_help` (3), P05's `print` (10, with the live lane against the local Ollama container's `qwen3:0.6b`) and the 11 shell tests.
    - The proxy logger saw no connection. `tools/` is unchanged from `main`.
  - Differential, evidence `6f7d42a5-8392-4bec-9e5f-d4c75a2fecdb`. Fresh probe directories, a scrubbed environment, `NO_COLOR` and a refusing loopback logger; print cases ran against loopback mock providers. Ryuzi was built at `9a46c09`.
    - Each of two runs covered 24 interactive launch pairs: entries 1–6 again, the child folder, both repository sequences, the repository root, the home directory, and two launches whose trust dialogs were open at once.
    - Each run also covered 13 print pairs: the workspace, its parent, home, the repository root and the subfolder's own record, trusted and untrusted; project headers trusted, untrusted and over the process's value; and project routing trusted and untrusted.
    - Every interactive pair matched with 0 differences, and every print pair matched outside ADR 0006's deliberate difference. Untrusted project routing reached the project's server on the comparator; on Ryuzi it went to the environment's server, with Ryuzi's notice.
    - The trust records after each launch matched:
      - children added none;
      - `repo\sub` recorded the root;
      - home recorded nothing;
      - both concurrent grants were kept on both sides.
    - Ryuzi changed `.ryuzi.json` only on a recorded acceptance and never in print mode, and it left only `ryuzi/` in the temporary directory.
    - A first print run against `a729988` (run 0) showed the allow line, the project header and project routing differing, which `9a46c09` fixed.
    - Hygiene: the logger saw no connection. The comparator hash was unchanged before the first and after the last probe. The 41 Credential Manager target names were unchanged. Only the host name was redacted, in 118 copies of comparator profile files.
  - Unverified:
    - everything the earlier comments list, except trust inherited from an ancestor directory, now delivered;
    - each new clearance's unmeasured cases:
      - a grandchild, links, drive roots and letter case;
      - repositories with commits, worktrees, a `.git` file, nested repositories, and declining in a repository or the home directory;
      - in print mode: local settings, additionalDirectories, hooks and MCP servers, apiKeyHelper, non-string env values, a custom header that repeats one the adapter sends, an invalid project file, and an untrusted `ANTHROPIC_MODEL`;
      - for the trust write: a process killed between the write and the rename, and other filesystems;
    - the tool loop (M4) and a project model setting (ADR 0020), narrowed out above.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, workflow under owner delegation: verified delivery of the ten recorded entries on `p02/w5-p02-merge-main-and-trust-inheritance` at `86a3b9102f25a96489250e52445c10001ca43764`, whose code is `9a46c09c115a7dcefe69328ca4069dfc2001a5ae` (`86a3b91` changes only records). The Parity, Standards and Spec checks of this workflow passed: Parity matched every recorded entry in two runs, and Standards and Spec approved with minor findings only. Both Delivery boxes are now checked, because the M1 scope (entries 1–6 and trust inherited from an accepted folder or repository root) and its negative paths were compared at S2 and S4 and matched. The print-mode entry, which the Delivery list names among the later entries without a box, was compared at S1 and S3 and matched in its narrowed scope; its tool loop and a project model setting stay pending.
  - Commits:
    - `72fbec01a60412f8fb1bb25f8c2eec4249a3c674` merges `main` `60fc892` into `cff88ac`. `95ddb2d94f5d18a9455fc3eb35298bff336bfaee` keeps one temporary-directory helper, and `7327b194f00cc648ee1fc81190c592382d9e03ca` makes the test roots fail instead of falling back.
    - Trust write: `e3ff41da983776c9aba7e87795da6fb4c5029c3a` (failing tests) and `c9cfc9fd790f33c31721eee410da682295028b4d` (fix).
    - Child folder, repository subfolder and home directory: `5cdc20820e29b819e8f0e5d57c1ea818bc5d11ac` (clearances, with the trust write's), `f9d2337a36cad8ad4a5da50ded2723896ad12f9b` (failing tests) and `a729988f442ebba1027d5dee708e871760a8862c` (implementation).
    - Print mode: `b80cf18aa14ee13ed1b55b0a4af6ab4e7d8eadef` (clearance and failing tests) and `9a46c09c115a7dcefe69328ca4069dfc2001a5ae` (implementation).
    - `86a3b9102f25a96489250e52445c10001ca43764` records wave 4's parity check and this wave's differential.
    - Entries 1–6 were implemented at `f96a294e6094839d02c893068d5eb87f5130cb0c`, with the fix rounds the comments above list, the last at `81329b14c15a00a2acbfbcb85ebd85c5e008b9d6`.
    - The git notes on `f96a294`, `81329b1`, `c9cfc9f`, `a729988` and `9a46c09` now carry the verified result. The commit that adds this comment records the delivery.
  - Test first, reproduced by the Standards review in a temporary worktree: at `e3ff41d` the four profile tests fail (the other grant is lost, the keys come out sorted, the old file is truncated, the error lacks the path); at `f9d2337` the three shell tests fail (the child folder gets a dialog, row 13 is ' ❯ No, exit', row 9 lacks the home sentence); at `b80cf18` the three print tests fail with empty stderr. All pass at `86a3b91`.
  - Checks at `86a3b91`, re-run independently by the Parity and Standards checks, with TEMP, TMP and `RYUZI_TEST_ROOT` under the probe root and the refusing proxy at the node's assigned loopback port:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes 82 tests, with 14 ignored; the Spec check also re-ran it.
    - `cargo test --locked -- --include-ignored` passes all 96: 55 unit tests, P01's `cli_root` (16), `cli_version` (1) and `terminal_help` (3), P05's `print` (10, with the live S6 lane against the local Ollama container's `qwen3:0.6b`) and `terminal_shell` (11). Every clearance's named test passed.
    - The proxy logger saw no connection. `tools/`, `fixtures/`, `docs/` and `plans/` are unchanged from `main`, which is still at `60fc892`.
  - Parity, evidence `40add5db-ab2f-43a2-b93e-efee22b67f36`, with its own driver, comparison and cases, independent of the implementer's differential `6f7d42a5-8392-4bec-9e5f-d4c75a2fecdb`:
    - Ryuzi was a debug build of `86a3b91`. Interactive cases ran on the conhost pseudo console. Print cases ran against loopback mock providers, with `ANTHROPIC_MODEL` set on both sides (ADR 0020).
    - Probe conditions: an environment built from scratch, fresh directories per case and side, `NO_COLOR`, a refusing loopback logger as proxy (and, interactively, as base URL), and a clean ancestor check before each batch and after the last.
    - Each of two runs covered 47 launch pairs, 35 interactive and 12 print. All 47 matched with 0 differences in both runs, outside ADR 0006's deliberate difference. A trial run of 17 pairs also matched.
    - Entries 1–6, 21 pairs per run: the shell with the Ctrl+C hint relaunch, the trust dialog with both focus wraps and the `env` row, the 102-character path at 80x24, four declines under cmd.exe after 45 lines, two workspaces, and the settings dialog at 136, 116 and 117 characters and under cmd.exe. The invalid settings file was left byte for byte. The Ctrl+C hint was gone 734-737 ms after the press on the comparator and 733-746 ms on Ryuzi (harness step times, not compared).
    - Child folder, 3 pairs per run: the child opened the composer directly, drew nothing on the main screen and left `.ryuzi.json` unchanged, and the trusted-record sets matched.
    - Repository subfolder and home directory, 9 pairs per run: the repository rows and 'Yes, I trust this folder and its repository' matched, and only the root was recorded. `repo` and `repo\sub2` opened the composer directly. `outer`, and `repo\sub` after `outer` was trusted, exited 1 with the stated hint, message and cursor rows. The home dialog matched under the fixture's re-wrap of the home sentence by name length; accepting there recorded nothing, the dialog asked again, and `home\child` showed the plain dialog.
    - Trust write, 2 pairs per run: two launches in one profile with both dialogs open. A accepted 6.4-8.2 s after its start, and B after A had exited. Both trust records were kept on both sides, and Ryuzi kept the seeded unrelated first key and the order of every key.
    - Print, 12 pairs per run: the home record and none; the repository root's record, the subfolder's own record and none; the workspace untrusted and trusted with the project header; a parent's record; the project header over the process value, untrusted and trusted; and project routing trusted and untrusted. Exit status, stdout under P05's JSON result rules, stderr bytes after identity, request count, destination, model, `x-api-key`, the project header and file effects matched. Ryuzi wrote no profile, project or workspace file, and the temporary directory gained only `ryuzi/`.
    - Deliberate difference (ADR 0006), untrusted project routing: the comparator sent the request to the project's base URL with the project's key. Ryuzi used the process environment's, and wrote its 'Ignoring 2 env entries …' line, with the remedy, right after the allow line.
    - Normalizations, only those the fixtures and clearances allow: identity (ADR 0001, 0004, 0005); the home sentence re-wrapped, in the two home-dialog launches per run only; trailing spaces and the hidden cursor's position; the uncompared composer rows (row 2, the auto-mode notice, the effort row and the mode footer), which held only that content on the comparator and were blank on Ryuzi; P05's JSON result rules; and the comparator's private profile format.
    - Hygiene: the comparator hash was unchanged before the first and after the last probe, the 41 Credential Manager target names were unchanged, and the logger saw no connection in the runs or the tests. Only the host name was redacted, in 190 copies of comparator profile files, and no real-profile content was found.
  - Reviews: Standards approved with eight minor findings and Spec with eight; none blocks. Each is listed under Unverified or Notes for the owner.
  - Unverified:
    - trust inheritance: a grandchild, a child reached through a link, a drive root as the trusted folder, letter-case differences, and a child with its own project settings;
    - repositories: commits, worktrees, a `.git` file, nested repositories, a repository rooted at the home directory, a home directory inside a repository rooted above it (Ryuzi's `TrustRoot::of` decides for the home directory first, and no fixture measures this; Spec), declining in a repository or the home directory, git on PATH, and a home record written by hand in an interactive launch;
    - print mode: local settings, additionalDirectories, hooks and MCP servers, apiKeyHelper, non-string env values, `ANTHROPIC_CUSTOM_HEADERS` set only in the process environment, control characters in its values, a custom header that repeats one the adapter sends, an invalid project file, an untrusted `ANTHROPIC_MODEL`, and where the notices appear relative to input errors;
    - trust write: a process killed between the write and the rename, an invalid `.ryuzi.json` written by another launch in between, two grants whose re-read and rename interleave (the last rename wins; Standards), and filesystems other than NTFS;
    - narrowed out of print mode and pending: the fixtures' Bash tool turn (M4) and a project model setting (a P05 cycle under ADR 0020);
    - carried over: the composer rows that need an Active Model; the logo cells, which are Ryuzi's own; the unlinked "Security guide" (ADR 0023), which a cell comparison does not see; colors, since every run used `NO_COLOR`; Windows Terminal and other hosts, resize, typing in the composer and composer header truncation at other widths; settings schema errors; and Esc 775-784 ms after Ctrl+C, where the comparator had restored the footer and Ryuzi still showed the hint (evidence `e80112a8`);
    - the temporary directory's location: TMP versus TEMP, and `RYUZI_TMPDIR` (every run set TMP and TEMP to one directory);
    - out of scope: the model origin display (M2, P06), fresh-profile onboarding, the command panels and the Fix path.
  - Notes for the owner:
    - Record corrections, not made here because this step records only the delivery:
      - `P02-print-trust.json` lists seven header names that Ryuzi skips from `ANTHROPIC_CUSTOM_HEADERS`, but `OWN_HEADERS` in `src/adapters/output/anthropic.rs` skips nine: it also skips Transfer-Encoding and Connection (Standards, Spec).
      - `P02-print-trust.json` builds on P05's print result, integrated on `main` at `3dbc9eaa57ea36e1749c273746d1bb39b54a0ba9`, but lists only P01 as a predecessor (Spec).
      - The wave-5 comment above says each run of the implementer's differential covered entries 1–6 again. Its 24 interactive pairs left out the four declines under cmd.exe, the settings dialog's Exit and Esc and its cmd.exe case, and the Ctrl+C hint expiry, which after the merge only their tests checked (Spec). The independent parity check then compared all of them, and they matched.
      - Spec's finding that project `env` over the process value was compared only in a trusted workspace no longer applies: the parity check compared it untrusted and trusted.
    - Contract points that rest on differential evidence (`6f7d42a5`, and now `40add5db`) with no fixture behind them: a parent folder's record does not trust a workspace in print mode, project `env` wins over the process value, both concurrent grants are kept, and the comparator prints the allow notice even for a text-only reply. A C09 characterization pass should add them to `print-trust-home-and-repo-subfolder.json`, `untrusted-project-values.json` and `trust-two-workspaces.json` (Spec).
    - Order of work (Spec): the trust write's failing tests and fix (`e3ff41d`, `c9cfc9f`) were committed before its clearance (`5cdc208`). The task assignment had scoped the entry.
    - The implementer's disclosures, with no observed effect: one `cargo test --test cli_version` run with TEMP and TMP in the real home's temporary directory and `RYUZI_TEST_ROOT` unset, which panicked before creating anything (it showed that `7327b19`'s helper fails); and two batches of `6f7d42a5` (the second run-1 batch and run 2) with no ancestor-marker check of their own beforehand. The checks before the trial and the first run-1 batch, and after run 2, found no markers.
    - Code (Standards, minor):
      - The unit-test helper `Scratch` in `src/adapters/output/profile.rs` falls back to the temporary directory when `RYUZI_TEST_ROOT` is unset, and compares it with the home directory as text, without the canonical check `tests/common::test_root` now makes (also Spec).
      - `custom_headers` in `src/adapters/output/anthropic.rs` checks header names but only trims values, so a bare CR, NUL or other control character reaches the HTTP writer. No new header line can be injected, and the destination stays the environment's.
      - Input adapters import output adapters directly (`tui.rs` uses `profile::home_dir`, `print.rs` uses `settings::PROJECT_FILE`), and `src/main.rs` holds the print-mode env overlay and computes `TrustRoot::of` twice. plans/001-product-design.md points dependencies inward through application ports.
      - `settings.rs` reads and parses the project settings file twice, in `project_values` and `project_settings`.
      - Stale docs in `profile.rs` (trust "keyed by the Workspace's absolute path"; `add_trust` "Marks this Workspace trusted") now that a repository root is recorded, and GLOSSARY.md has no trust or `TrustRoot` entry.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, integration under owner delegation: `w5/tip` (`4eae552`), which carries `p02/w5-p02-merge-main-and-trust-inheritance` (`8dd81d6`) and the [wave 5 report](../waves/w5.md), was merged into `main` with `--no-ff` as `1dcc292f037a8e782a179bba8cf8385d2d809551`, without conflict. On that commit `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass in the root crate, and so do the ignored lanes: `terminal_shell` 10/10, `terminal_help` 10/10 and the live print lane 1/1 against the local Ollama server. fmt, Clippy with `-D warnings` and the tests pass in `tools/conpty-capture` (2/2) and `tools/mock-provider` (13/13).
  - Integrated, delivered and verified: the M1 scope (S2 on the conhost pseudo console and S4) and print-mode trust in its narrowed scope (S1 and S3), with the parity check `40add5db-…` (47 pairs per run, no difference in either run outside ADR 0006's deliberate difference) and the implementer's differential `6f7d42a5-…`. With this record P02 is complete for M1 under ADR 0018, and P03 qualifies for clearance.
  - Accepted with the integration and left for P02 follow-ups or a C09 pass (wave 5 report, findings 5, 6, 8 and 9): `P02-print-trust.json`'s header list (seven names, where the code skips nine) and its missing P05 predecessor; the four contract points that rest only on `6f7d42a5-…` and `40add5db-…`; the `Scratch` unit-test helper's fallback to the temporary directory; and the review notes in the preceding comment, among them the `record_trust` interleaving window and control characters in `ANTHROPIC_CUSTOM_HEADERS` values.
  - Still unverified: the items in the preceding Unverified list.
- 2026-12-07, workflow under owner delegation, wave 6: delivery of five follow-ups on `p02/w6-p02-trust-window-header-ctl`, code at `61138cc277f648490f47ea08467b4666aae1bcd5`. The branch starts from `p03/w6-p03-composer-exit-esc-modes` (`e1febb0`) and merges `c09/w6-c09-schema-git-ask-p02-points` as `696446d`; `p02/w5-p02-merge-main-and-trust-inheritance` and `main` were already ancestors. The five follow-ups:
  1. the `record_trust` interleaving window;
  2. the `Scratch` test root;
  3. control characters in `ANTHROPIC_CUSTOM_HEADERS` values;
  4. `P02-print-trust.json`'s header list and P05 predecessor;
  5. the four points that rested only on differentials, now backed by C09's wave 6 fixtures.
  - Commits:
    - `caff3662833a111bd315fe3dfb1d037e99beb142` records the three new clearances, amends `P02-print-trust.json` and `P02-trust-two-workspaces.json`, and queues a C09 item.
    - `39c6996c4bcce5001f5557b7c68487a4d080eed9` adds the failing tests.
    - `01a4e3a4c85513001c10cca49b31b0b64abf5fa9` adds the global state file's lock and the `Scratch` root check.
    - `498e271bea13108f6eb1f5935e8f3bd8c6851a45` refuses a custom header value that keeps a CR, and drops project env values that hold a NUL.
    - `61138cc277f648490f47ea08467b4666aae1bcd5` fails a write at once when the profile folder refuses the lock file.
    - The commit that adds this comment records the differential in the clearances.
  - Test first, at `39c6996`, with TEMP, TMP and `RYUZI_TEST_ROOT` under the probe root:
    - Interleaving, unit tests: B's grant was lost, and the stale lock stayed.
    - Interleaving, pseudo console: the same-moment pair lost A's grant. The two fixture orders passed.
    - Control characters: the CR case sent the request and printed the reply.
    - Fixture-backed points: the env-over-process, text-only notice and parent-folder tests passed, as the wave 5 differential had found.
    - `Scratch`: with `RYUZI_TEST_ROOT` unset, a stand-in home under the probe root and TEMP inside it spelled in other letter case, the profile tests passed and wrote under that home. After `01a4e3a` they fail with "lies in the home directory" and create nothing, and a drive root fails too.
  - Checks at `61138cc`:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes 145 tests, with 35 ignored.
    - The ignored lanes:
      - unit tests 103;
      - `cli_root` 22 and `cli_version` 1;
      - `print` 19, with the live lane against the local Ollama server at 127.0.0.1:11434;
      - `terminal_shell` 12/12, `terminal_help` 10/10 and `terminal_exit` 5/5.
    - `terminal_composer` passed 7 of 8 in three full runs and 8 of 8 in a fourth. P03's `lone_esc_hold_in_the_dialogs` drew a key 33 to 36 ms after its write, where the limit is 20 ms. It passed alone 3 of 3 times, and with `lone_esc_hold_and_meta_pairs` 2 of 2. The tree at `696446d`, built in a scratch copy, passed the full lane twice and the pair twice.
    - The keys that test times are handled without a profile write; in its classic-renderer context the profile is written only at launch. The failure is recorded as unverified, not as a pass.
    - `two_launches_granting_trust_at_once_keep_both_records` passed in four runs: three alone at `498e271` and one in the lane at `61138cc`.
    - `tools/`, `fixtures/`, `docs/` and `plans/` are unchanged by this branch's own commits.
  - Differential, evidence `22c1ebed-c899-4877-98b8-66fcf9911d63`, run with this cycle's own driver. Ryuzi was a debug build of `61138cc`. Print cases ran against loopback mocks with `ANTHROPIC_MODEL` set on both sides; interactive cases ran on conhost at 120x40. Two runs:
    - Control characters, 9 pairs per run, with the prompt on stdin and `-p` alone: CR, LF, TAB and DEL from the process environment and from a trusted project, and NUL from the project. Stdout, stderr, exit status, request count and the custom header line's bytes matched. The message was identical, and the TAB and DEL lines came through byte for byte.
    - CR with JSON output, outside the fixture: the comparator wrote its JSON result with `is_error` true and the message as `result`, and exited 1. Ryuzi reported the message on stderr and exited 1, the boundary its clearance claims no parity for. This case is queued in C09.
    - Print trust and the allow notice, 8 pairs per run: the trusted parent folder's case, projectEnvOverProcess's three cases and textOnlyNotice's four. Exit status, stdout (for JSON output its type, subtype, is_error, result, num_turns and permission_denials), stderr after identity, request count and the custom headers matched.
    - Concurrent grants, 3 pairs per run: the fixture's two orders and a same-moment pair.
      - The dialog rows after identity matched, every launch exited 0 on both sides, both records were kept, and no poll saw a record disappear.
      - There was no request. Ryuzi's profile gained no file, and the temporary directory gained only `ryuzi/`.
      - Ryuzi's same-moment Enter writes came 7 and 8 ms apart.
      - The comparator's came 221 and 252 ms apart from a common start. Comparator-only runs that started B 50 to 250 ms before A brought them to 21 to 218 ms apart, with both records kept each time.
      - All times are observed, not compared.
    - Hygiene:
      - The comparator hash was unchanged before the first and after the last probe, and the 41 Credential Manager target names were unchanged.
      - The refusing logger at the node's assigned loopback port saw no connection in the probes or the tests.
      - No ancestor marker sat above the probe root, and the probe roots were removed.
      - The scan found no account name, host name, home path or real-profile content, so nothing was redacted (REDACTIONS.md).
      - Once, after Ryuzi's B launch, its harness job still held one process when the harness returned (a-exits-first, run 2). Closing the job ended it; the launch had already exited 0.
  - Unverified:
    - two grants within 20 ms on the comparator, which the differential reached only at 21 ms;
    - a lock left by a stopped launch while another waits, two launches removing one stale lock, a profile folder that refuses new files, more than two launches, and filesystems other than NTFS;
    - control characters:
      - JSON and stream-json output for a refused value;
      - line breaks at either end of a value, other C0 controls, characters above U+00FF, and control characters in names;
      - repeated names, a refused value under the name Authorization (worded differently by the comparator, by static reading), and an untrusted project's env;
    - whether the comparator drops only the NUL entry or the whole project env;
    - `lone_esc_hold_in_the_dialogs` under load, as above;
    - everything the earlier comments list as unverified.
  - Note for the owner: `tests/common::test_root` still has no drive-root check, which `Scratch` now has. That is a separate cleanup, not made here.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, workflow under owner delegation: verified delivery of the five wave 6 follow-ups on `p02/w6-p02-trust-window-header-ctl` at `ce182010866918279a8b729fed50744c1c9cbd65`, whose code is `61138cc277f648490f47ea08467b4666aae1bcd5` (`ce18201` changes only records). The Parity, Standards and Spec checks of this workflow passed: Parity matched all five entries, and Standards and Spec approved with minor findings only. Both Delivery boxes were already checked for the M1 scope and stay checked. The five follow-ups refine the trust write and the print entry, and the Delivery list gives them no box of their own, so no box changes. Each was compared and matched as below; the `Scratch` entry is test infrastructure, checked by its stated run with no comparator differential by design.
  - Commits:
    - `caff3662833a111bd315fe3dfb1d037e99beb142` (clearances and the C09 queue item), `39c6996c4bcce5001f5557b7c68487a4d080eed9` (failing tests), `01a4e3a4c85513001c10cca49b31b0b64abf5fa9` (the lock and the `Scratch` root), `498e271bea13108f6eb1f5935e8f3bd8c6851a45` (the header check), `61138cc277f648490f47ea08467b4666aae1bcd5` (a refused lock fails at once) and `ce182010866918279a8b729fed50744c1c9cbd65` (the differential and the delivery comment).
    - The branch starts from `p03/w6-p03-composer-exit-esc-modes` (`e1febb0`) and merges `c09/w6-c09-schema-git-ask-p02-points` as `696446d`. `main` (`8c7c0a500c69e0b3faee5433f4d196570d45ecee`) is an ancestor and unchanged.
    - The git notes on `01a4e3a`, `498e271` and `61138cc` carry the verified result. The commit that adds this comment records the delivery.
  - Test first, at `39c6996`, reproduced by the Standards review in a temporary detached worktree:
    - `two_grants_whose_read_and_rename_interleave_are_both_kept` failed ('grant B was lost'), and `a_lock_left_by_a_stopped_launch_is_removed` failed with the lock file left.
    - `two_launches_granting_trust_at_once_keep_both_records` failed on its same-moment pair, which lost one record (A's in the implementer's run, B's in the review's). Its two fixture orders passed.
    - `print_custom_header_control_characters_as_measured` failed: the CR case sent the request and printed 'Mock reply.'.
    - The three fixture-backed print tests passed already, because they back behavior delivered in wave 5.
    - Never seen failing: the unit test `a_custom_header_value_with_a_line_break_refuses_the_variable`, which arrived with the implementation in `498e271`, so the numbering among several headers was not seen failing (Standards).
    - `Scratch` (Parity, also Standards): with `RYUZI_TEST_ROOT` unset, a stand-in home under the probe root and TEMP and TMP inside it in other letter case, the tree at `696446d` passed 9 of 9 profile tests and a watcher saw `ryuzi-unit-<pid>-failed-write` created under that home. At `ce18201` the seven `Scratch` tests fail with 'lies in the home directory' and create nothing (the stand-in held 2 entries before and after). With `RYUZI_TEST_ROOT` under the probe root, 11 of 11 profile tests pass and leave nothing. The drive-root check was verified by reading the code only, because a fault would write at a drive root.
  - Checks at `ce18201`, re-run independently by the Parity, Standards and Spec checks with TEMP, TMP and `RYUZI_TEST_ROOT` under the probe root and the refusing proxy at the node's assigned loopback port:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes 145 tests with 35 ignored: 103 unit, `cli_root` 22, `cli_version` 1, `print` 18 and `terminal_shell` 1.
    - Ignored lanes, run once each by Parity: `terminal_shell` 11 of 11, `terminal_exit` 5 of 5, `terminal_help` 10 of 10 and `terminal_composer` 8 of 8. Standards and Spec each also passed `terminal_composer` 8 of 8 in one full run, `lone_esc_hold_in_the_dialogs` included, and Spec passed that test alone once.
    - `two_launches_granting_trust_at_once_keep_both_records` passed 3 of 3 in Parity (once in the lane, twice alone) and once each in Standards and Spec. One Standards run that reused binaries built at `39c6996` is not counted; its rerun with its own target directory passed.
    - The live Ollama print lane was not re-run by the checks; it is outside these entries and passed in the implementer's run at `61138cc`.
    - The branch's own commits change nothing under `tools/`, `fixtures/`, `docs/` or `plans/`, so no gate Status changed.
  - Parity, evidence `7508d8bd-8b9f-4e90-ade0-040268854369`, with its own driver and cases, independent of the implementer's differential `22c1ebed-c899-4877-98b8-66fcf9911d63`:
    - Ryuzi was built from an export of `ce18201`. Probe conditions: a scrubbed environment, fresh directories per run and side, `NO_COLOR`, the refusing loopback logger as proxy, and loopback mocks for print cases with `ANTHROPIC_MODEL` set on both sides.
    - Runs: 33 print cases per run, twice, plus a smoke run; 4 kinds of concurrent grant pairs per run at 120x40 on conhost, twice, plus a smoke pair; and the sequential two-workspace flow twice. No difference was found beyond product identity (the window title, the product name and the command name).
    - Interleaved grants (S2), 9 pairs: concurrentGrants' two orders (A exits first, B 300 ms later, holds of 3 and 6 s; B exits first), a pair started together and a pair with B 50 ms earlier. Both trust dialogs matched each other and the fixture's rows after identity, both composers opened in the alternate buffer with the product and version on row 1 and `~\A` or `~\B` on row 3, every launch exited 0 and none was ended by the harness, and the state after exit was identical. The profile ended with exactly A's and B's records with `hasTrustDialogAccepted` true, A first, and no 20 ms poll saw a record disappear. There were no requests and no proxy connection, the workspaces stayed empty, Ryuzi's profile held only `.ryuzi.json` and the seeded `settings.json`, and its temporary directory only `ryuzi/`.
    - Control characters (S1, S3), 36 pairs: the fixture's 9 cases in the cleared stdin form and, beyond the clearance, in the fixture's argument form, twice each. CR: the same 214-byte stdout message and LF, empty stderr, exit 1 and no request. LF: 'X-C09-Ctl: a' was sent. TAB and DEL: the relayed header bytes equal the fixture's hex. NUL: no custom header, exit 0. Every sending case sent 1 request for `claude-opus-5-5` and printed 'Mock reply.' and LF. The settings file, workspace and home were unchanged, Ryuzi's profile was untouched, and its temporary directory held only `ryuzi/`.
    - Header list: `P02-print-trust.json` lists exactly the nine names `OWN_HEADERS` skips and names P05 at `3dbc9ea`, which is on `main`. A Ryuzi-only check set all nine names in mixed letter case in `ANTHROPIC_CUSTOM_HEADERS`: none of their values was sent, and the other custom header was.
    - Fixture-backed points (S1, S3), two runs each: the parent folder's record in print mode, with the remedy naming `<home>/outer/ws`; projectEnvOverProcess, where untrusted and trusted send only the project header and the process-only control sends the process header; and textOnlyNotice with one entry, two entries, one entry with JSON output, and trusted with empty stderr. The rest of `P02-print-trust.json`'s cases and `untrusted-project-values.json`'s print cases also matched, against a text-only mock. Compared: exit status, stdout (text byte for byte; for JSON the type, subtype, is_error, result, num_turns and permission_denials), stderr after identity and path normalization, request count and models, the custom header bytes and the file effects.
    - Regression: the sequential flow (A accepts, B declines with Esc, A relaunches) matched in both runs apart from 'Run claude again' against 'Run ryuzi again'. A's relaunch went straight to the composer, the profile held only A, and there was no request.
    - Observed, not compared: the comparator's same-moment Enter writes came 15-353 ms apart over 5 pairs, two below 20 ms (15 and 16 ms), with both records kept each time and the second appearing 262-680 ms after the first. Ryuzi's came 1-62 ms apart and its records 15-61 ms apart, and polls saw the lock file. No fixture covers this.
    - Hygiene: the comparator hash was unchanged before the first and after the last probe, the 41 Credential Manager target names were unchanged in every batch, and the logger saw no connection. No marker file sat above the probe root. The identity scan of 1114 files found nothing, and the dummy keys were masked (REDACTIONS.md). The probe directory was removed and no process was left.
  - Reviews: Standards approved with six minor findings and Spec with four; none blocks. Each is listed under Unverified or Notes for the owner.
  - Unverified:
    - two grants within 20 ms as a characterized contract: the comparator kept both at 15 and 16 ms in the parity check (`7508d8bd`), but no fixture covers it; C09's queued item covers its characterization;
    - the lock: a lock left by a stopped launch while another waits; two launches removing one stale lock, whose age check and removal are two steps, so both could proceed (Standards, Spec); a lock another launch is still deleting, which on Windows also refuses `create_new` and is then taken for a refusing folder (Standards, Spec); a profile folder that refuses new files, a path `61138cc` adds without a test; a launch killed while it holds the lock, which delays the next launch's boot-record write, before its first frame, by up to 10 s (Spec); more than two launches; filesystems other than NTFS and hosts other than conhost;
    - control characters: JSON and stream-json output for a refused value; line breaks at either end of a value; other C0 controls; characters from U+0080 up, which Ryuzi sends as UTF-8 (U+0080-U+00FF is in neither of the clearance's lists; Spec); control characters in names; repeated names and their letter case in the count; the '<i> of <n>' numbering among several headers and which invalid header is reported first, which rest on static reading (Spec); the line-break position after characters outside the Basic Multilingual Plane, where Ryuzi counts Unicode scalar values and the comparator UTF-16 code units (Standards); a refused value named Authorization; an untrusted project's env; interactive mode;
    - whether the comparator drops only the NUL entry or the whole project env;
    - how the comparator treats a repeated own header;
    - `Scratch`'s drive-root check, read but not run;
    - `lone_esc_hold_in_the_dialogs` under machine load: it failed 3 of 4 full-lane runs in the implementer's checks (a key drawn 33-36 ms after its write, limit 20 ms) and passed in one full-lane run each of Parity, Standards and Spec;
    - everything the earlier comments list as unverified.
  - Notes for the owner:
    - Record corrections, not made here because this step records only the delivery:
      - `P02-trust-write-interleaving.json` says this cycle's differential compares same-moment grants with the comparator, but its unverified list leaves out that the implementer's differential never got two comparator grants within 20 ms (Spec). The parity check has since seen 15 and 16 ms (`7508d8bd`); the clearance and C09's queue item, which says the closest was 21 ms, could cite it.
      - The same clearance says a write refused the lock where no lock exists fails 'as the write itself failed before the lock'. That holds only when the state changes: `update_file` now takes the lock before it knows whether anything changed, so a no-op update (`hasUsedBackslashReturn` already true, or a boot check that changes nothing) in a folder that refuses new files now fails, and `start_renderer` turns that error into `Verdict::Clear`, ignoring a recorded `fullscreenAutoDisabled` (Standards). Its 'no launch leaves it after exit' holds only for launches that exit normally (Spec).
      - `P02-custom-header-control-characters.json` states the '<i> of <n>' numbering in general, while only 'distinct header 1 of 1' was measured. The numbering among several headers, the header reported first and values with U+0080-U+00FF should be marked as static reading or unverified (Spec).
      - `P02-unit-test-root.json` records seam 'none: test infrastructure' and an `infrastructure` evidence key instead of a family's fixtures or accepted ADRs, a new record shape while D9 is open; the owner may accept it or ask for another form (Standards, Spec).
    - Code (Standards, Spec, minor):
      - `Lock::take` in `src/adapters/output/profile.rs` fails at once when `create_new` is refused and the lock is then gone; retrying `create_new` a few times before concluding the folder refuses would close the deleting-lock window.
      - A lock that cannot go stale, such as an exclusive-share handle opened with `FILE_FLAG_DELETE_ON_CLOSE` or `File::try_lock`, would avoid the 10 s rule and the stale-lock race (Standards).
      - `Scratch`'s doc comment says it works as in `tests/common::test_root` but lists a drive-root check `test_root` lacks, and the two helpers repeat each other and can drift (Standards). `tests/common::test_root` still has no drive-root check (implementer; a separate cleanup).
      - `custom_headers` in `src/adapters/output/anthropic.rs` counts header names case-sensitively, although HTTP names are case-insensitive (Standards).
    - Made here: the previous comment named the refusing logger by a fixed port and the machine's probe root by its path; it now names the node's assigned loopback port and the probe root.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, integration under owner delegation: `w6/tip` (`4815842`), which carries `p02/w6-p02-trust-window-header-ctl` (`8b83035`) with its bases `p03/w6-p03-composer-exit-esc-modes` (`e1febb0`) and `c09/w6-c09-schema-git-ask-p02-points` (`8db12e4`), and the [wave 6 report](../waves/w6.md), was merged into `main` with `--no-ff` as `ca04280312e0e9f245c0473e0000f9f914b0beb1`, without conflict; its tree equals `w6/tip`'s. On that commit the root crate passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, and `cargo test --locked -- --ignored --test-threads=1` passes the pseudo-console lanes and the live S6 print lane; both tools pass fmt, Clippy with `-D warnings` and their tests; and all 196 fixtures and 67 clearances parse. The [wave 6 report](../waves/w6.md#integration-and-gates) records the counts.
  - Integrated, delivered and verified: the five wave 6 follow-ups as the Integrated line names them, with the parity check `7508d8bd-8b9f-4e90-ade0-040268854369` and the implementer's differential `22c1ebed-c899-4877-98b8-66fcf9911d63`; the `Scratch` entry is test infrastructure, checked by its stated test. Both Delivery boxes stay checked. The lock also covers P03's boot-record and backslash-flag writes (wave 6 report, finding 7).
  - P01, P02 and P05 each branch from P03 and were verified separately. Their combination on `main` is covered by the tests above, not by a parity run (wave 6 report, finding 5).
  - Accepted with the integration and left for a P02 follow-up (wave 6 report, findings 4 and 5): [P02-print-trust.json](../clearances/P02-print-trust.json) still says print mode reads no model setting, which P05's cycle 3 now reads; [P02-trust-write-interleaving.json](../clearances/P02-trust-write-interleaving.json) says the differential compared same-moment grants, though the comparator's closest pair in `22c1ebed-…` was 21 ms apart and only `7508d8bd-…` saw 15 and 16 ms; [P02-custom-header-control-characters.json](../clearances/P02-custom-header-control-characters.json) clears the numbering among several headers, which rests on static reading, and lists U+0080–U+00FF in neither list; `Lock::take` should retry `create_new` before treating a lock as refused, and the stale-lock race is open; `lone_esc_hold_in_the_dialogs` has a load-sensitive 20 ms bound. The `infrastructure` evidence key of [P02-unit-test-root.json](../clearances/P02-unit-test-root.json) waits for the owner's confirmation, listed under Open decisions in the [delivery map](../../../plans/README.md).
  - Still unverified: the items in the preceding Unverified list.
- 2026-12-07, owner confirmation under delegation: a clearance for a test-only entry may record its evidence under an `infrastructure` key, as [P02-unit-test-root.json](../clearances/P02-unit-test-root.json) does. The [tracker conventions](../../../docs/agents/issue-tracker.md) and the [delivery map](../../../plans/README.md)'s Wave 6 notes state the rule, and the record needs no change.
