# Verification: F15 Distribution and support

The second agent's check of the draft (docs-restructure-parity-audit R10, AC4 of ticket 21), on 2026-12-18. It read this folder, the `modules/` folder of the reference build 2.1.337 and the code, after merging the integration tip `f1577035`, which holds the root spec's D45 and D46. It then read the first implementer's report and checked the rows it named as weakest (its rulings on the small form of the diagnosis command, `import`, `/feedback` and `/bug`, `/restart` and the version limits) first.

## Method

- **Reference evidence, every row.** Each quote in `spec.md` and `research/surface.md` was searched as a literal string in the chunk its cell names. One of the draft's quotes was not there (see the surface list fixes); after the fixes all 116 are found, and none is longer than 15 words.
- **Reference behaviour, every requirement row.** The code around each quote was read: the `doctor` report builder and its collector (`chunk-4kzdaxvx.js`, `chunk-vpx0v5ah.js`), the version limits (`chunk-0ky9nj1r.js`), the `/restart`, `/import`, `/heapdump` and `/release-notes` descriptors and their gates (`chunk-apeq4vjx.js`, `chunk-qz62vwve.js`, `chunk-48dbct1s.js`), the `import` subcommand (`chunk-sk23fbq3.js`) and the uses of the family's variables.
- **Ledger proofs, every row.** Each cited `<file>::<function>` exists, and each cited test was read to see whether it shows the row's behaviour.
- **Ownership.** The surface list was compared with `run/surface-duplicates.tsv` and with F14's draft (`git show docs/rewrite-specs--20:...`, read only), under the run's ownership rules for verifiers.

## Rows checked

| Row | What was checked | Result | Fix |
|---|---|---|---|
| R1 | the `doctor` subcommand's description and the report header; the two proofs run `ryuzi doctor` in a pipe with a fresh profile and assert the whole report and that no request reaches a listening port | holds | none |
| R2 | the report lists `invalidEntries` of the settings errors as `file › path: message` with a `Suggested fix:` line; the closing line depends only on `warnings`, which the collector fills with installation, sandbox and helper warnings, never with settings errors | mismatch: the acceptance example said an invalid settings file stops the report from ending with `No installation issues found.`; the row did not name `Suggested fix:` | R2 and its example say that a settings error is not a warning and the closing line stays; `Suggested fix:` joins the surface list; the ledger gap names it |
| R3 | `Permission rules that may not work as written` and its list | holds | none |
| R4 | the reference checks only `BASH_MAX_OUTPUT_LENGTH` and `CLAUDE_CODE_MAX_OUTPUT_TOKENS` against their limits; the cited proof asserts only that a Provider key comes from the environment | mismatch: the proof does not show the row's behaviour, so `partial` was not earned | the ledger row is `unmeasured`, with the two variables in its gap |
| R5 | the report prints `NODE_EXTRA_CA_CERTS` as set or not set; the proofs assert that a synthetic secret, the profile, home and workspace paths and the user name are absent, and that the environment keys' values are absent (the whole report is compared) | holds | none |
| R6 | the header holds `Running:`, a `Commit:` line, `Platform:` and `Search:`; Ryuzi's report opens with `Ryuzi <version>` | mismatch: the commit line was not listed, and the ledger gap said Ryuzi's report has no version line | R6 names the commit; `Commit:` joins the surface list; the gap says the version line is Ryuzi's own design |
| R7 | the installation facts and the installation checks behind `DISABLE_INSTALLATION_CHECKS` (`chunk-25gsfr1p.js`) | holds | none |
| R8 | the connectivity check asks the API host, and the sign-in host when signed in, and prints `answered HTTP <status> in <ms> ms` | holds | none |
| R9 | the report also prints `Managed settings (fetched)` and `Managed settings (cached)`, both copies of the organization's remote settings | mismatch: two lines missing | both join R9 and the surface list |
| R10 | `Organization policy`, `API provider: ... (chosen by your organization)` and the `Remote Control` section | holds | none |
| R11 | `DISABLE_DOCTOR_COMMAND` or the command switched off (`GFr` in `chunk-qz62vwve.js`) removes the closing pointer to `/doctor`; `/checkup` is its alias | holds | none |
| R12 | `/heapdump` is hidden but enabled, behind the policy gate `allow_heap_dump` | holds | none |
| R13 | the proofs covered help and the install refusal, not version or `doctor` in a fresh profile | weak | added `apps/cli/tests/cli_root.rs::short_aliases_in_a_fresh_pipe` (version) and `apps/cli/tests/cli_doctor.rs::a_fresh_profile_reports_missing_settings_and_signed_out_providers`; the gap says they run the test build, not a fetched release |
| R14 | `install [target]`, `--force`, `/install` and the success line | holds | none |
| R15 | `update` and `upgrade`, `DISABLE_UPDATES` (which also stops `install`), the version cap, the mirror and the concurrency messages | holds | none |
| R16 | `DISABLE_AUTOUPDATER`, `DISABLE_UPDATES`, `CLAUDE_CODE_AUTOUPDATER_DISABLED_BY_HOST` and `CLAUDE_CODE_PACKAGE_MANAGER_AUTO_UPDATE` feed the auto-updater's switch | holds | none |
| R17 | the limits are read from `policySettings` only; the subcommands `update`, `install` and `doctor` are exempt, and a limit that is not a valid version is logged and ignored; Ryuzi lists both keys as known setting keys (`crates/ryuzi-engine/src/adapters/output/settings.rs`) | mismatch: the exemption and the invalid-version case were missing, and the gap said Ryuzi reads neither key | R17, its example, Current state and the ledger gap say so |
| R18 | `/restart` is enabled only on macOS and Linux and only when the vendor's flag `tengu_fancy_wand` is on (`W9n`, `cTs`); no setting or variable turns it on (the flag override variable is read only in internal builds) | mismatch: deferred to the further platforms phase, where the run's vendor-flag rule withdraws it | Withdrawn under product-parity/D46; D8 and the notes say why |
| R19 | the `/release-notes` descriptor; Ryuzi lists the command without a panel | holds | none |
| R20 | `/import` has `isEnabled:cRt`, `cRt` reads the vendor flag `tengu_import` (default off); without it `claude import` prints that the import is not yet available, and the `import` options parse | mismatch: the draft's quote of the refusal had straight quotes where the reference has backticks and is not in the chunk; the flagged import was deferred where the vendor-flag rule withdraws it | R20 keeps the subcommand's answer without the flag (deferred, D15); the new R26 withdraws `/import` and the import itself under product-parity/D46; the refusal item and its quote are corrected; D9 is rewritten |
| former R22 | `/feedback`, `/bug`, `CLAUDE_CODE_SEND_FEEDBACK`, `DISABLE_BUG_COMMAND`, `DISABLE_FEEDBACK_COMMAND` | mismatch: the orchestrator's ruling gives them to F14 | the row and its five surface items are removed and the number not reused; D7, the Summary, the notes and the completeness statement say so; the migration file's row for the old feedback ticket points to F14 |
| R23 | `WT_SESSION` detection; no harness drives Windows Terminal | holds | none |
| R24 | the native build targets of `chunk-48dbct1s.js` | holds | none |
| R25 | `ENABLE_LOCKLESS_UPDATES`, `ENABLE_PID_BASED_VERSION_LOCKING`, `CLAUDE_CODE_DOWNLOAD_DEADLINE_MS_FOR_TESTING`, `CLAUDE_CODE_DEV_RAW_CHANGELOG_URL` change nothing a user observes | holds | none |
| D1 to D11 | each decision against the rows above | mismatch in D7, D8 and D9 | rewritten with R18, R20, R26 and the F14 ruling |

25 rows checked (the draft's R1 to R25; R26 comes from R20's fix), 10 mismatches or weak proofs, all fixed.

Other fixes:

- spec.md, Constraints: the sample covers every requirement row; the draft said the family has fewer than 20 rows, which was not true.
- research/surface.md: 78 rows (the draft's 79, minus the five F14 items, plus `Commit:`, `Suggested fix:`, `Managed settings (fetched)` and `Managed settings (cached)`); the env-var count of the completeness statement is 12.

Checked and left as they are:

- D45: every option of the family is a subcommand option and is written with its subcommand path.
- D46: `/heapdump` and `purge` are hidden, not disabled, so their rows stay deferred.
- The two Ryuzi behaviours that no ADR records (the refusal lines of `install`, `update` and `upgrade`, and the format of `ryuzi doctor`) stay under Current state and Behaviour, as the draft has them.

## Rerun of the searches

After the fixes above, the searches of the root spec's extraction method were run again on 2026-12-18 in Git Bash from the reference's `modules` folder, with the root spec's commands unchanged.

| Kind | Root spec's count | Rerun | F15's items in the rerun |
|---|---|---|---|
| `option` | 124 registrations, 121 option-class lines | 124, 121 | the 11 subcommand options of the surface list |
| `subcommand` | 77 | 77 | the 7 subcommands of the surface list |
| `slash-command` | 101 | 101 | `heapdump`, `import`, `install` and `restart` are among the 101; `bug` and `feedback` are too and stay F14's; `upgrade` stays F04's. `/release-notes` and `/doctor` are not matched by the pattern and come from reading `chunk-apeq4vjx.js` and `chunk-qz62vwve.js` / `chunk-q28p4etq.js`, as the completeness statement says |
| `setting-key` | 237 | 237 | the 5 keys of the surface list |
| `env-var` | 1427 registry names, 390 `process.env` names, 1547 distinct | 1427, 390, 1547 | the filter words of the completeness statement list 118 names. 11 of the 12 F15 names are among them; `CLAUDE_CODE_DEV_RAW_CHANGELOG_URL` is in the registry but no filter word matches it. The three F14 names `CLAUDE_CODE_SEND_FEEDBACK`, `DISABLE_BUG_COMMAND` and `DISABLE_FEEDBACK_COMMAND` are among the 118 |
| `other` | no count (read by hand) | every quote of `spec.md` and `research/surface.md` searched as a literal string in its chunk | 116 quotes, 0 missing |

The draft's completeness statement said "about 140" names for the env-var filter; the rerun counts 118, and the statement now says so.

## Boundary items

| Item | Listed by | Owner by the verifier's rules | Why |
|---|---|---|---|
| `/bug`, `/feedback`, `CLAUDE_CODE_SEND_FEEDBACK`, `DISABLE_BUG_COMMAND`, `DISABLE_FEEDBACK_COMMAND` | F14 R28 and R29 (draft); removed from F15 | F14 | the orchestrator's ruling of 2026-12-18 02:50 |
| `CLAUDE_CODE_STALL_TIMEOUT_MS_FOR_TESTING` | F05 R44 | F05 | already withdrawn there |
| `DISABLE_ERROR_REPORTING` | F14 R38 (draft) | F14 | telemetry to the vendor |
| `CLAUDE_CODE_DIAGNOSTICS_FILE` | no list (F14's draft lacks it) | F14 | a hosted worker's diagnostics |
| the vendor-announced minimum version warning, `chunk-ybfb2tsq.js`: "or later is required for your organization" | no list | F14 | it depends on the vendor's service |
| the report's `Anthropic sign-in:` line | no list | F04 | sign-in |
| the alias `/update` of `/restart` | F03 | F03 | aliases (f03 D3) |
| `/upgrade` | F04 | F04 | the vendor's plans |
| the `sandbox` subcommands, plugin `install`, `uninstall` and `update`, `import-conversations` | F08, F10, F06 | as listed | their families' subjects |
| `cleanupPeriodDays`, `preferredNotifChannel`, `channelsEnabled`, `allowedChannelPlugins` | F06, F02, F11 | as listed | their families' subjects |
