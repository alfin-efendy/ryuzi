---
id: f01-cli-and-print/02
type: story
title: "Parser shapes match their recorded fixtures"
status: ready-for-agent
blocked_by: []
covers: [R4, R8, R9]
areas: [cli/parser-fixtures]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Parser shapes match their recorded fixtures

## Outcome

Every version, short-flag, attached-value, unknown-option and hidden-option shape that the reference recorded is compared with Ryuzi in a test, and Ryuzi matches it. Demo path: run the new test of the parser fixtures and see each recorded invocation pass.

## Why

The rows are pinned as non-successful only, or are compared by no test. Where the reference succeeds and Ryuzi refuses (an operand around `--version`, `-v --help`, `-h --version`, `-vx`), the reference's result is the target: open behaviour follows the reference and no ADR decides otherwise. Spec: f01-cli-and-print R4, R8, R9.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The mock Provider and the fresh-profile helpers of `apps/cli/tests/common` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/cli/version-operand-positions.json` and `tests/fixtures/cli/short-version-help-precedence.json`, when each recorded invocation runs (`--version a b`, `a --version`, `-v --help`, `-h --version`), then stdout is `<version> (Ryuzi)` and LF, stderr is empty and the exit status is 0. The fixtures' stdout template is `{packageVersion} (Ryuzi)` (ADR 0001, ADR 0003). Verify: a test at the executable seam compares both fixtures.
- [ ] AC2 Given `tests/fixtures/cli/combined-short-and-verbose-forms.json`, `tests/fixtures/cli/combined-continue-prompt.json`, `tests/fixtures/cli/parser-short-and-unknown.json` and `tests/fixtures/cli/attached-value-and-subcommand-option-shapes.json`, when each recorded invocation runs, then it ends as the recording says. The cases of each fixture, with the values the recordings hold:
  - `-pc` and `-cp` with no input and no key: stdout empty, exit 1, no request, and stderr is `Error: No deferred tool marker found in the resumed session. Either the session was not deferred, the marker is stale (tool already ran), it exceeds the tail-scan window, or the conversation was copied in from elsewhere. Provide a prompt to continue the conversation.` and LF.
  - `--foo --bar`: stderr `error: unknown option '--foo'` and LF only, exit 1. `--unlisted-one --unlisted-two --unlisted-three` and the reverse order report only their first option.
  - `--verbose -v`: the version line only, with no `Commit:` line, exit 0. `--verbose -V`: `error: unknown option '-V'`, exit 1.
  - `--verbose` alone, stdin at EOF and stdout piped: print mode's no-input error `Error: Input must be provided either through stdin or as a prompt argument when using --print`, exit 1.
  - `--verbose=1`: `error: unknown option '--verbose=1'`, then `(Did you mean --verbose?)`, exit 1. `--input-format=nope`: `error: option '--input-format <format>' argument 'nope' is invalid. Allowed choices are text, stream-json.`, exit 1, with no `-p`.
  - `-vx`: the version line, exit 0, as for `-v`. `mcp --verison`: `error: unknown option '--verison'` with no suggestion, exit 1.
  - `-pc CONTINUE_SECOND` and `-cp CONTINUE_SECOND` after a first run of the same working directory: the second run continues that Session, so its request carries the first exchange before the new prompt. With no earlier Session the same argv starts a fresh Session. Stdout is compared by the members the fixture lists for `stdoutJson` (`type`, `subtype`, `is_error`, `result`, and a `session_id` equal to the first run's), because durations and ids vary.
  - `-pd PARSER_FILTER PARSER_PROMPT` and `-p -d PARSER_FILTER PARSER_PROMPT`: stdout `PARSER_DONE` and LF, stderr empty, exit 0, one request whose prompt block is `PARSER_PROMPT` and whose messages do not hold `PARSER_FILTER`. The debug files that the fixture lists for the split form belong to ticket 24 and are not compared here.
  Verify: a test at the executable seam compares the four fixtures.
- [ ] AC3 Given `tests/fixtures/cli/sdk-url-duplicates.json`, when `-p --sdk-url x --sdk-url x --model <model>` and `-p --sdk-url x --sdk-url y --model <model>` run, then stdout is empty, the exit status is 1, no request is sent, and stderr is one line: for the identical pair the line of `tests/fixtures/cli/sdk-url-refusals.json` `$.cases[0].stderrUtf8` (`could not parse "x" as a URL`), and for the different pair the line of `$.cases[4].stderrUtf8` (`conflicting --sdk-url occurrences`), each with the substitutions of ADR 0022 ("the hosted backend" for "Anthropic's backend"). Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger rows of R4 and R8 and R9 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. The tests that pin these shapes as non-successful are replaced in the same change by the comparing tests, because they now contradict the recordings. They are `uncleared_boundaries_stay_non_successful_in_a_fresh_pipe` and the `--sdk-url x --sdk-url y` entry of `PINNED_CHECK_USES` in `apps/cli/tests/cli_root.rs`. The pins of shapes whose result does not change stay as guards.

## Scope

Owns: cli/parser-fixtures.
Touches shared: the root parser (changed only where a recording differs).
Out of scope: the effect of a hidden option, which belongs to the family of its subject (R9 owns the parse and the check messages only). The debug log files of `-d` (24). The `-pc` message when `RYUZI_DISABLE_DEFERRED_TOOL_RESUME` is set, which no fixture records. Combined forms the fixtures do not cover: `-V` with `-h` or `--help`, `-h -v`, `-xv`, `--verbose=` with an empty value, and three or more unknown options other than the recorded ones.

## Hints (may be stale)

The existing pins are in `apps/cli/tests/cli_root.rs`; the fixtures are under `tests/fixtures/cli/`. The fixture of `-vx` writes its stdout template as `{packageVersion} (Claude Code)`, which is the reference's own line: Ryuzi's is `<version> (Ryuzi)`.

## Open questions

None.
