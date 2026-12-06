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

Blocked by: none for the recorded entries: [the Ratatui shell at 120x40](../clearances/P02.json), [the trust dialog at 120x40](../clearances/P02-trust-dialog-120x40.json), [the trust dialog at 80x24](../clearances/P02-trust-dialog-80x24.json), [declining trust](../clearances/P02-trust-decline.json), [trust across two workspaces](../clearances/P02-trust-two-workspaces.json), [the invalid project settings dialog](../clearances/P02-invalid-project-settings.json), [the trust record's write](../clearances/P02-trust-write.json), [trust in a child folder](../clearances/P02-trust-child-folder.json) and [trust in a repository subfolder and the home directory](../clearances/P02-trust-git-subfolder-and-home.json), each under seeded onboarding, and [print-mode trust and project values before trust](../clearances/P02-print-trust.json) with a configured model ([ADR 0020](../../../docs/adr/0020-require-a-configured-model-in-print-mode.md)). The model origin display is not a P02 entry for M1: [ADR 0018](../../../docs/adr/0018-show-the-model-origin-with-the-active-model.md) moves it to M2, where P06 delivers it with the Active Model. The trust dialog draws "Security guide" without a link ([ADR 0023](../../../docs/adr/0023-security-guide-without-a-link.md)), and a launch leaves at most an empty `ryuzi/` in the temporary directory ([ADR 0019](../../../docs/adr/0019-leave-at-most-an-empty-ryuzi-temporary-directory.md)). Every other entry requires its own scoped cycle: fresh-profile onboarding ([ADR 0021](../../../docs/adr/0021-no-start-up-reachability-check.md)), settings schema errors, the command panels and the Fix path, and in print mode the tool loop (M4) and a model setting (a P05 cycle under ADR 0020). The composer rows that depend on an Active Model or a model's capabilities (the header's model and billing labels, the auto-mode notice, the effort indicator and the mode footer) wait for M2 provider access and selection and M4 permission modes.

## Delivery

- [ ] M1 scope ([ADR 0018](../../../docs/adr/0018-show-the-model-origin-with-the-active-model.md)), which completes P02 for M1:
  - entries 1–6: the Ratatui shell at 120x40, the trust dialog at 120x40 and 80x24, declining trust, trust across two workspaces with no cross-project grant, and the safe failure of the invalid project settings dialog;
  - trust inherited from an accepted folder or repository root, as [trust in a child folder](../../../fixtures/terminal/trust-child-folder.json) and [trust in a repository subfolder and the home directory](../../../fixtures/terminal/trust-git-subfolder-and-home.json) record it.
- [ ] Compare the M1 scope and its negative paths at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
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
