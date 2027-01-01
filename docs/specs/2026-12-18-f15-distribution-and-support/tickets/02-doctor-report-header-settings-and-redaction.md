---
id: f15-distribution-and-support/02
type: story
title: "The doctor report follows the reference in its header, settings errors and redaction"
status: ready-for-agent
blocked_by: []
covers: [R1, R2, R5]
areas: [cli/doctor]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: The doctor report follows the reference in its header, settings errors and redaction

## Outcome

`ryuzi doctor` prints the report in the reference's order. It opens with the header `Ryuzi doctor` and an empty line. It lists each invalid settings entry under `Invalid settings`, with its file, key path, error and `Suggested fix:` line where there is one. It lists warnings with their `Fix:` lines, or ends with `No installation issues found.` when there is no warning. It lists the errors of the project settings of an untrusted workspace without a trust prompt, sends no request, prints no credential, secret, prompt or conversation, and exits 0 once the report is printed. Demo path: run `ryuzi doctor` in a pipe in a folder with an invalid user settings file and a synthetic secret.

## Why

R1, R2 and R5 are `partial`: the report is Ryuzi's own design and nothing records the reference's. Spec: f15-distribution-and-support R1, R2, R5 (product-parity/D11).

## Interfaces

Consumes (exists at this ticket's base):
- `report()` in `apps/cli/src/adapters/input/cli/doctor.rs` and its tests in `apps/cli/tests/cli_doctor.rs` (existing).
- `ProjectSettings::Invalid(SettingsError { file, line, column })` in `crates/ryuzi-engine/src/adapters/output/settings.rs`, which is all that Ryuzi knows of a bad settings file at this base: a syntax error (existing). A value that the schema refuses, with its key path and message, is f09-settings-and-policy/07's. It does not exist here, and this ticket does not build it.
- `BUILD_COMMIT` and `version(verbose)` in `apps/cli/src/adapters/input/cli.rs` (existing, ADR 0012).

Produces (exact, because 03 builds on it):
- `report()` in `apps/cli/src/adapters/input/cli/doctor.rs` builds the report from an ordered list of sections, and a section with nothing to say is left out.
- The order of the list: the header, `Invalid settings`, then the settings notices, then the sections that ticket 03 adds, then either the warnings or the closing line `No installation issues found.`. The settings notices have no heading: an empty line, then `- <message>` and the detail on the next line for each (`chunk-4kzdaxvx.js`, `vTc`). Ryuzi has none yet, so that place is empty.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build started through the harness of `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` (a print case with argv `doctor`, a fresh profile, loopback only, nothing read from the user's home), when it runs with a user settings file that is not valid JSON (written with `prepare`) and no warning, then its stdout, stderr and exit status are recorded as a fixture under `tests/fixtures/cli/`, with the spans that name the product marked. A second case puts a lower-case tool name in `permissions.allow` of the user settings file, to record an entry that has a `Suggested fix:` line. A third case writes an invalid project settings file into the working folder. The other lines are recorded as they come and marked as outside this ticket's comparison: the lines of R6 (`Running:`, `Commit:`, `Platform:`, `Search:`) belong to ticket 03, and the lines of R7, R8, R10 and R11 (`Path:` to `Last update attempt:`, `API connectivity`, `Organization policy:`, `Remote Control` and the last line that points to `/doctor`) are deferred. Verify: manual: the fixture and the measuring notes exist, the pull request names the reference build, and the ledger rows of R1, R2 and R5 name the fixture.
- [ ] AC2 Given a user settings file that is not valid JSON, when `ryuzi doctor` runs in a fresh pipe, then stdout starts with `Ryuzi doctor` and an empty line, holds `Invalid settings` and one entry with the file and the error as the fixture shows them, and ends with `No installation issues found.` and LF. The entry has a `Suggested fix:` line only if the fixture's entry for a syntax error has one. Verify: a test in `apps/cli/tests/cli_doctor.rs` compares the header, the `Invalid settings` section and the closing line with the fixture, and leaves out the lines that AC1 marks as outside this ticket's comparison and Ryuzi's own lines (AC6).
- [ ] AC3 Given an entry that has a suggestion, then the line after the entry is two spaces and `Suggested fix: ` and the suggestion. Given a list of warnings, then the report has `N warning found` or `N warnings found`, then `- <issue>` and `  Fix: <fix>` for each, and no closing line. At this ticket's base Ryuzi has no source of warnings (ticket 11 adds the first one), so the test passes the entries to the section builder. Verify: unit tests of the section builder in `apps/cli/src/adapters/input/cli/doctor.rs`, with the forms taken from `chunk-4kzdaxvx.js` and, for the suggestion, from the entry that AC1 records.
- [ ] AC4 Given an untrusted workspace (a fresh profile has granted it no trust) with an invalid project settings file, when `ryuzi doctor` runs in a pipe, then the report lists that file under `Invalid settings`, no trust question is asked and no request reaches a recording Provider. The reference's side of this case is not recorded, because the harness's working folder is always trusted (TASK-HEADER). It rests on the description of `doctor` in `chunk-sk23fbq3.js` ("Reads settings files in the current directory without a trust prompt") and on the acceptance example of R1. Verify: a test in `apps/cli/tests/cli_doctor.rs` that replaces `an_untrusted_workspace_skips_project_settings`.
- [ ] AC5 Given a user settings file that holds a synthetic secret, a Provider key in the environment, a synthetic prompt and a Session record in the profile, when `ryuzi doctor` runs, then none of the four strings appears in stdout or stderr. The Provider key shows only as Ryuzi's existing line `Anthropic: key from the environment`. Verify: a test in `apps/cli/tests/cli_doctor.rs`.
- [ ] AC6 Given any case above, then the exit status is 0 once the report is printed, because the reference's `doctor` ends with `is(0)` after the report whatever it lists (`chunk-4kzdaxvx.js`). Ryuzi's `Result: ...` line and its problem count are gone, because the closing line replaces them. Ryuzi's own lines (`Profile folder:`, the three settings states, `Credential store:`, the Provider sign-in lines and `Terminal:`) stay, as F04's subject (spec notes), between the header and the closing line. Verify: tests in `apps/cli/tests/cli_doctor.rs` that replace the three tests that expect `Result:` or exit 1.
- [ ] AC7 The ledger rows of R1, R2 and R5 are `delivered` with the new tests and the fixture as proof, or `partial` with the case that stays unrecorded named in the gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, environment, pipes and a fresh profile, with a recording Provider that fails on any request. The recording side uses the stock harness (TASK-HEADER), which runs only the cases it can make.

## Edge cases to pin

- A settings error is not a warning: the closing line is still printed.
- A notice about a settings file that is neither an error nor a warning stands in its place without a heading. Most of them come from managed settings (F09), which add theirs when they exist.
- A section with nothing to say is left out. A missing settings file is not an entry.
- A backtick in a printed value is removed, as the reference's `p()` does (`chunk-4kzdaxvx.js`).
- The report is for the user, not for a Provider. ADR 0025's own-wording rule covers only prose sent to a Provider, so the words of the report follow the fixture, with only the identity spans replaced (ADR 0003).

## Scope

Owns: cli/doctor (the header, the settings and warning sections, the closing line, redaction, the exit status).
Touches shared: `apps/cli/src/adapters/input/cli/doctor.rs`, which ticket 03 also changes.
Out of scope: the sections of ticket 03, the installation facts (R7), the connectivity check (R8), `/doctor` (R11), and the schema errors and suggestions of rules that f09-settings-and-policy/07 and /14 build.

## Hints (may be stale)

The reference evidence is `chunk-4kzdaxvx.js` (function `vTc`, the report builder) and `chunk-sk23fbq3.js` (the subcommand). The reference's settings errors come from the list that `yCn` splits into notices and invalid entries. The measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder apply, and the reference lies outside the repository, so this runs in a worktree. A live run that uses a sign-in needs the owner's go-ahead. The existing assertion that no profile, home or workspace path is printed is replaced by AC5, because R2 lists the file, and the print notice of f09-settings-and-policy/07 also prints the absolute path.

## Open questions

None.
