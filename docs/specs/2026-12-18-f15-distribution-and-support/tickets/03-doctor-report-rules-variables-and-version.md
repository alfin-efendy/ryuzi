---
id: f15-distribution-and-support/03
type: story
title: "The doctor report lists permission rule warnings, invalid variables and the version lines"
status: ready-for-agent
blocked_by: [02]
covers: [R3, R4, R6]
areas: [cli/doctor]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The doctor report lists permission rule warnings, invalid variables and the version lines

## Outcome

The report lists the permission rules that may not work as written, each environment variable whose value is invalid or capped (`BASH_MAX_OUTPUT_LENGTH`, `RYUZI_MAX_OUTPUT_TOKENS`) with the reason, and the lines `Running:`, `Commit:`, `Platform:` and `Search:`. Demo path: run `ryuzi doctor` with `BASH_MAX_OUTPUT_LENGTH=abc` and a deny rule `Bash(command:ls)` in the user settings file.

## Why

R3, R4 and R6 are `unmeasured`: nothing records these parts of the reference's report. Spec: f15-distribution-and-support R3, R4, R6. `RYUZI_MAX_OUTPUT_TOKENS` is the reference's `CLAUDE_CODE_MAX_OUTPUT_TOKENS` under ADR 0004, and Ryuzi never reads the `CLAUDE_CODE_` name.

## Interfaces

Consumes (exists at this ticket's base):
- `report()` in `apps/cli/src/adapters/input/cli/doctor.rs` builds the report from an ordered list of sections (from 02).
- `BUILD_COMMIT` in `apps/cli/src/adapters/input/cli.rs`, empty for a build without git metadata (existing, ADR 0012).
- The search of the Grep and Glob tools runs inside the executable (`crates/ryuzi-engine/src/adapters/output/search.rs`, existing), so Ryuzi never needs a ripgrep on the path.
- No check of permission rules exists at this base: the code has no text such as `matches no known tool` or `as a raw string`. This ticket builds it. f09-settings-and-policy/14 (another spec, no edge) builds the shorter start-up rows of the same reference check (`chunk-cw4tx8gp.js`, function `Sgc`, and `chunk-w5hzhzjk.js`, function `jEe`). Whichever ticket lands second reuses the check of the first.

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build started through the harness of `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` (a print case with argv `doctor`, a fresh profile, loopback only), when `doctor` runs, then its stdout is recorded as a fixture under `tests/fixtures/cli/` for these cases, with the spans that name the product marked:
  - a fresh profile, for the lines `Running:`, `Commit:`, `Platform:` and `Search:` (the harness has no ripgrep on the path);
  - a user settings file with these rules, one for each of deny and ask: `Write(src/**)`, `Bash(command:ls)` and a tool name that no tool has, and the same three as allow rules;
  - the variable `BASH_MAX_OUTPUT_LENGTH` and the variable `CLAUDE_CODE_MAX_OUTPUT_TOKENS`, each set to `abc`, to `200000abc`, to `0`, to a value above its limit, and to exactly the limit that the capped case reports.
  Verify: manual: the fixtures exist, the pull request names the reference build, and the ledger rows of R3, R4 and R6 name them.
- [ ] AC2 Given a fresh profile, when `ryuzi doctor` runs, then the report has `Running: <type> (<version>)`, `Commit: ` and the first 12 characters of `BUILD_COMMIT` (the line is left out when `BUILD_COMMIT` is empty), `Platform: ` and the platform in the fixture's form, and `Search: OK ` with the fixture's word in parentheses, in the places the fixture gives them. `<type>` is the word the fixture shows for the reference's executable started from a folder of its own, because Ryuzi's executable is fetched by hand too. `<version>` is Ryuzi's own version. The `Not working` form has no counterpart, because Ryuzi's search runs inside the executable. Verify: a test in `apps/cli/tests/cli_doctor.rs` compares these four lines with the fixture.
- [ ] AC3 Given the rules of AC1, when `ryuzi doctor` runs, then the section `Permission rules that may not work as written` lists a `- ` line for each rule that the fixture lists, in the fixture's wording with Ryuzi's names. The rule syntax stays as written (ADR 0025). A rule that the fixture does not list is not listed. Verify: a test in `apps/cli/tests/cli_doctor.rs` compares the section with the fixture.
- [ ] AC4 Given each variable value of AC1, when `ryuzi doctor` runs with the variable set as `BASH_MAX_OUTPUT_LENGTH` or as `RYUZI_MAX_OUTPUT_TOKENS`, then the section `Environment variables` lists `- <name>: <reason>` in the fixture's wording: an `Invalid value "<value>" (using default: <default>)` form for a value that is not a number or is not above 0, and a `Capped from <value> to <limit>` form for a value above the limit. A value at exactly the limit is not listed. The limits are the fixture's. By the reference's source they are 30000 and 150000 for `BASH_MAX_OUTPUT_LENGTH` (`chunk-jwqx1m71.js`), and the limits of the model `claude-opus-4-6` for the output tokens, whichever Model is active (`chunk-4kzdaxvx.js`). Given `CLAUDE_CODE_MAX_OUTPUT_TOKENS` set to an invalid value and `RYUZI_MAX_OUTPUT_TOKENS` unset, then nothing is listed. Verify: tests in `apps/cli/tests/cli_doctor.rs`, one for each recorded value.
- [ ] AC5 Given a rule, a value and a variable that are within their limits, when `ryuzi doctor` runs, then neither section appears. An empty variable counts as unset. Verify: a test in `apps/cli/tests/cli_doctor.rs`.
- [ ] AC6 The ledger rows of R3, R4 and R6 are `delivered` with the new tests and fixtures as proof. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, environment, pipes and a fresh profile. The recording side uses the stock harness (TASK-HEADER).

## Edge cases to pin

- A variable that is not a number, a number with letters after it, which the reference's parser may take for the number, a value of 0, and a value at exactly its limit.
- A rule in each of the user, project and local files: the reference reads the rules from disk only.
- A backtick in a printed rule or value is removed, as the reference's `p()` does.
- The section order: `Permission rules that may not work as written` comes before `Environment variables`, and both come before the warnings or the closing line (`chunk-4kzdaxvx.js`). Between the two the reference prints notes on managed settings files that are links (`chunk-3ttvc3vm.js`, `Jgr`). Ryuzi has none until F09 reads managed files, and the place stays free for them.
- 2.1.353 fixed a `Search:` line that said OK when the bundled search program fails. Ryuzi's search runs inside the executable, so there is no such case (AC2).
- `ryuzi doctor` makes no request and prints no credential, as ticket 02 requires.

## Scope

Owns: cli/doctor (rule warnings, variables, version lines).
Touches shared: `apps/cli/src/adapters/input/cli/doctor.rs`, changed by ticket 02 first, and the permission rule code (`crates/ryuzi-engine/src/domain/permission.rs` today), which f09-settings-and-policy/14 also changes.
Out of scope: the installation facts of the report (R7), making a request or the Bash tool follow these variables (f05-turns-and-streaming/06 for the output tokens, f08-actions-and-tools/02 for `BASH_MAX_OUTPUT_LENGTH`), and the refusal of a malformed rule in the `/permissions` panel (F09).

## Hints (may be stale)

The reference evidence is `chunk-4kzdaxvx.js` (the report), `chunk-48dbct1s.js` (function `BEo`, the check of a variable), and `chunk-cw4tx8gp.js` (function `Sgc`). By the source, a rule gets one of three forms: `Permission <behavior> rule "<rule>" matches no known tool — check for typos.`, a raw-string form for `Bash(command:...)`, and `Permission <behavior> rule (<source>): <warning>`. The recording decides the exact words. The rule texts are shown to the user and are not sent to a Provider, so ADR 0025's own-wording rule does not apply to them.

## Open questions

None.
