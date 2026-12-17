# Ledger: F15 Distribution and support

Requirements: [spec.md](spec.md). Rules: product-parity R8 and R14.

The ticket cell names the work ticket of each open row. Every other row of spec.md is `deferred` (held by ticket 09) or withdrawn and has no ledger row.

| Requirement | State | Proof or gap | Ticket |
|---|---|---|---|
| R1 | partial | `apps/cli/tests/cli_doctor.rs::a_fresh_profile_reports_missing_settings_and_signed_out_providers; apps/cli/tests/cli_doctor.rs::doctor_makes_no_request_and_names_environment_keys` gap: the report is Ryuzi's own design (`apps/cli/src/adapters/input/cli/doctor.rs`), not the reference's header and sections; it skips the project settings of an untrusted workspace, where the reference reads them without a trust prompt (`apps/cli/tests/cli_doctor.rs::an_untrusted_workspace_skips_project_settings` pins the skip); nothing records the reference's report | f15-distribution-and-support/02 |
| R2 | partial | `apps/cli/tests/cli_doctor.rs::invalid_user_settings_are_a_problem_and_nothing_identifying_is_printed` gap: Ryuzi marks the file `invalid` and counts it as a problem; it has no `Invalid settings` section with the entry's path, error and `Suggested fix:` line, no warnings with `Fix:` lines and no `No installation issues found.` line; nothing records the reference's report | f15-distribution-and-support/02 |
| R3 | unmeasured | gap: nothing records the permission rule warnings of the reference's report, and Ryuzi's report has none | f15-distribution-and-support/03 |
| R4 | unmeasured | gap: Ryuzi's report says only whether a Provider key comes from the environment (F04's subject); it checks the value of no variable, where the reference checks `BASH_MAX_OUTPUT_LENGTH` and `CLAUDE_CODE_MAX_OUTPUT_TOKENS` against their limits, and nothing records the reference's section | f15-distribution-and-support/03 |
| R5 | partial | `apps/cli/tests/cli_doctor.rs::invalid_user_settings_are_a_problem_and_nothing_identifying_is_printed; apps/cli/tests/cli_doctor.rs::doctor_makes_no_request_and_names_environment_keys` gap: no case puts a prompt or a Session in the profile and checks that the report leaves it out | f15-distribution-and-support/02 |
| R6 | unmeasured | gap: Ryuzi's report has a version line of its own design and no commit, platform or search tool line, and nothing records the reference's | f15-distribution-and-support/03 |
| R13 | partial | `apps/cli/tests/cli_root.rs::root_help_in_a_fresh_pipe; apps/cli/tests/cli_root.rs::short_aliases_in_a_fresh_pipe; apps/cli/tests/cli_doctor.rs::a_fresh_profile_reports_missing_settings_and_signed_out_providers; apps/cli/tests/cli_root.rs::install_update_and_upgrade_say_the_build_is_replaced_by_hand` gap: these run the built executable from a test's fresh folders, not a fetched release; no release artifact exists, and no check runs the fetched executable on a clean Windows account (AS6) | f15-distribution-and-support/06 |
| R17 | unmeasured | gap: nothing records the reference's start with a version outside the managed limits; Ryuzi accepts both keys as known setting keys and acts on neither | f15-distribution-and-support/04 |
| R19 | unmeasured | gap: Ryuzi lists `/release-notes` in its menu and has no release notes panel; nothing records the reference's panel | f15-distribution-and-support/05 |
| R23 | unmeasured | gap: no harness drives Windows Terminal yet; every AS2 comparison runs on conhost until this certification (ADR 0001, product-parity/D33) | f15-distribution-and-support/08 |
