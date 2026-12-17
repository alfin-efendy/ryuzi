# Ledger: F15 Distribution and support

Requirements: [spec.md](spec.md). Rules: product-parity R8 and R14.

The ticket cells stay `—` until ticket 39 of the docs-restructure-parity-audit plan cuts this family's tickets and names the work ticket of each open row.

| Requirement | State | Proof or gap | Ticket |
|---|---|---|---|
| R1 | partial | `tests/cli_doctor.rs::a_fresh_profile_reports_missing_settings_and_signed_out_providers; tests/cli_doctor.rs::doctor_makes_no_request_and_names_environment_keys` gap: the report is Ryuzi's own design (`src/adapters/input/cli/doctor.rs`), not the reference's header and sections; it skips the project settings of an untrusted workspace, where the reference reads them without a trust prompt (`tests/cli_doctor.rs::an_untrusted_workspace_skips_project_settings` pins the skip); nothing records the reference's report | — |
| R2 | partial | `tests/cli_doctor.rs::invalid_user_settings_are_a_problem_and_nothing_identifying_is_printed` gap: Ryuzi marks the file `invalid` and counts problems; it has no `Invalid settings` section with the file's errors, no warnings with `Fix:` lines and no `No installation issues found.` line; nothing records the reference's report | — |
| R3 | unmeasured | gap: nothing records the permission rule warnings of the reference's report, and Ryuzi's report has none | — |
| R4 | partial | `tests/cli_doctor.rs::doctor_makes_no_request_and_names_environment_keys` gap: Ryuzi names the Provider keys it found in the environment; it does not check the values of the variables the reference checks, and nothing records the reference's section | — |
| R5 | partial | `tests/cli_doctor.rs::invalid_user_settings_are_a_problem_and_nothing_identifying_is_printed; tests/cli_doctor.rs::doctor_makes_no_request_and_names_environment_keys` gap: no case puts a prompt or a Session in the profile and checks that the report leaves it out | — |
| R6 | unmeasured | gap: Ryuzi's report has no version, platform or search tool line, and nothing records the reference's | — |
| R13 | partial | `tests/cli_root.rs::root_help_in_a_fresh_pipe; tests/cli_root.rs::install_update_and_upgrade_say_the_build_is_replaced_by_hand` gap: no release artifact exists, and no check runs the fetched executable on a clean Windows account (AS6) | — |
| R17 | unmeasured | gap: nothing records the reference's start with a version outside the managed limits, and Ryuzi reads neither key | — |
| R19 | unmeasured | gap: Ryuzi lists `/release-notes` in its menu and has no release notes panel; nothing records the reference's panel | — |
| R23 | unmeasured | gap: no harness drives Windows Terminal yet; every AS2 comparison runs on conhost until this certification (ADR 0001, product-parity/D33) | — |
