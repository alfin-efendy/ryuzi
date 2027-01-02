---
id: f09-settings-and-policy/07
type: story
title: "A skipped settings file writes the recorded notice in print mode"
status: ready-for-agent
blocked_by: []
covers: [R9, R10, R11]
areas: [settings/errors]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: A skipped settings file writes the recorded notice in print mode

## Outcome

In print mode a settings file with a syntax error or a refused value is skipped whole, writes the recorded notice on stderr with the schema's messages, and the run ends with exit 0. A refused permission rule or an unknown hook event removes only that entry. Demo path: run `ryuzi -p` with an invalid user, project and local file and compare stderr, the exit status and the files applied with the recordings.

## Why

Print mode writes no notice for a skipped file, and the four fixtures of the skipped files and the schema messages are compared by no test. The fixtures leave some cases unmeasured: several problems in one file, invalid files in several sources at once, the limit of problems per file, an enumeration message, an unknown member in a nested object, `$schema` and `--output-format stream-json`. Spec: f09-settings-and-policy R9, R10, R11.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 09 builds on it):
- The problem list of a settings file: one entry for each problem, holding the key path and the schema's message.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/settings/settings-skipped-print.json` holds several problems and files, the limit of ten, nested and enumeration values, skipped entries, `$schema` and the three output formats, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given the cases of `tests/fixtures/settings/settings-schema-errors-print.json`, `invalid-user-settings-print.json`, `invalid-project-settings-print.json` and `invalid-local-settings-print.json`, when a print run starts, then the invalid file is skipped whole with its `env`, the other sources apply, the exit status is 0, the file is left unchanged byte for byte, and stderr is exactly the recorded notice. An unknown top-level key is not an error: the file applies and stderr is empty. Verify: a test at the print seam compares each fixture.
- [ ] AC3 The notice is a first line, one line for each problem and a last line, so one problem gives three lines. The first is `These settings did not load, so nothing in them is in effect, including hooks, permission rules and sandbox settings, though environment variables they already set can stay:`. A problem line is two spaces, the file's absolute path, and for a value problem a space and the key path in parentheses, then a colon, a space and the schema's message. The last is `Fix each problem listed, then start Ryuzi again. For settings sent with applyFlagSettings, shown as SDK inline settings, send them again instead.` The files are `{profile}\settings.json`, `{workspace}\.ryuzi\settings.json` and `{workspace}\.ryuzi\settings.local.json` (ADR 0004, ADR 0005). `Ryuzi` replaces the product name (ADR 0003), and the protocol word `applyFlagSettings` stays (ADR 0037). Verify: a test at the print seam compares the notice of each fixture of AC2, an untrusted workspace included.
- [ ] AC4 Given a value the schema refuses, then the problem line names the key path and the schema's message: `model` with `Expected string, but received number`, `permissions.allow` with `Expected array, but received string`, and a syntax error with `Invalid or malformed JSON` and no line or column. The messages of the cases of AC1 are as recorded. Verify: a test at the print seam compares the fixtures of AC2 and AC1.
- [ ] AC5 Given `--output-format json`, then stderr is empty, the exit status is 0 and the result object does not mention the skipped file. Given `--output-format stream-json`, stderr is empty, the exit status is 0 and no event on stdout holds the notice (`stream-json`). Verify: a test at the print seam compares the last case of `settings-schema-errors-print.json` and the fixture of AC1.
- [ ] AC6 The ledger rows of R9, R10, R11 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Edge cases to pin

The cases named here are in `tests/fixtures/settings/settings-skipped-print.json`.

- Problem lines go by source: user, project, local (`two-sources`, `three-sources`, `untrusted-all`). Within a file the order is not the file's order: `permissions.allow` comes before `model` both ways round (`two-problems`, `two-problems-reversed`).
- A file shows at most ten problems. One more line follows them: two spaces, `… and <n> more in <path>` (`ten-problems`, `twelve-problems`, `twelve-problems-two-files`). An element of a list is named `companyAnnouncements.0`.
- A message is cut at 500 UTF-16 code units (`nested-hooks-unknown-event`).
- An enumeration reads `Invalid value. Expected one of: "disable"`, with every allowed value in quotes (`enum-bypass`, `enum-default-mode`). A value that is no object reads `Expected object, but received array`, and `null` reads `Invalid or malformed JSON` (`top-array`, `top-null`). A directory in place of a file reads `Settings file could not be read: EISDIR: illegal operation on a directory, read` (`file-is-directory`).
- A trailing comma and a comment are syntax errors. An empty file, a blank file and a byte order mark are not (`file-trailing-comma`, `file-comment`, `file-empty`, `file-blank`, `file-bom`).
- An unknown member inside `permissions` is accepted. `$schema` may be any string, and a number is refused (`permissions-unknown-member`, `schema-member-other`, `schema-member-number`).
- A hook matcher or hook list that cannot be loaded skips the whole file and has a message of its own beside the schema's (`nested-hooks`, `nested-hooks-deep`).
- A permission rule that cannot be read or is not a string, and an unknown hook event, remove only that entry. The file applies. These lines stand under `These settings entries were skipped; the rest of each source is in effect:`, after the lines of skipped files, with the same last line (`entry-bad-rule`, `entry-non-string`, `nested-hooks-unknown-event`, `entry-and-file`). With `--output-format json` or `stream-json` they are not written either (`json-output-entry`, `stream-json-entry`).
- `ryuzi doctor` shows the same problem list under `Invalid settings` (f15-distribution-and-support/02). A key inside a refused rule or value is masked there as `<token>` (F15 R5), where the reference prints it. The notice on stderr follows the recording.

## Scope

Owns: settings/errors.
Touches shared: none.
Out of scope: The interactive dialog (08). The schema of a key that another family owns, whose ticket adds its checks to the problem list, such as `sandbox` (f08-actions-and-tools/41). The line and column of a syntax error, which only the dialog shows (`Invalid or malformed JSON (line L, column C)`, 08).

## Open questions

None.
