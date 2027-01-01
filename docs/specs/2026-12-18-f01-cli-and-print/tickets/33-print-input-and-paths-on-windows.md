---
id: f01-cli-and-print/33
type: story
title: "Pipes without a writer, empty records, ~ and short temp paths follow 2.1.358"
status: ready-for-agent
blocked_by: []
covers: [R16, R17, R23, R45]
areas: [print/input-and-paths]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: Pipes without a writer, empty records, ~ and short temp paths follow 2.1.358

## Outcome

Four small changes of print mode's input and paths hold in Ryuzi. Demo path: run `ryuzi -p hello --debug-file=~/run.log` in a shell that does not expand `~`. The log stands in the home folder.

## Why

The changelog changes delivered behaviour. Spec: f01-cli-and-print R16, R17, R23, R45.

- 2.1.339: with stdin a named pipe that nothing has connected to, "`-p` now warns there, and stream-json input exits with an error". Ryuzi's text input writes its warning for an unreadable pipe. Its stream-json input takes the failed read as the end of the input (`read_records` in `apps/cli/src/adapters/input/print/records.rs`) and ends without a word.
- 2.1.352: a stream-json run failed "when a user message with empty `content` followed a reply". Ryuzi takes the empty content as a prompt and sends an empty user message.
- 2.1.339: "Fixed `~` not being expanded in some flags written with `=`, such as `--settings=~/settings.json` and `--debug-file=~/debug.log`". Ryuzi expands `~` in neither.
- 2.1.339, Windows: temp paths become long names "where `%TEMP%` has a short (8.3) name". Ryuzi uses `%TEMP%` as it stands (`crates/ryuzi-engine/src/adapters/output/temporary.rs`).

## Interfaces

Consumes (exists at this ticket's base):
- The stdin reader, the debug log and the temporary root (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode, when stdin is a named pipe without a client, with text input and with stream-json input, when a stream-json record with empty content, with an empty list and with a list of one empty text block is the first record and follows a reply, when `--debug-file` and `--settings` get `~/<file>` with `=` and as a separate word, and when `%TEMP%` is a short name, then stdout, stderr, the exit status, the requests and the paths that the run names are recorded. Verify: the new fixture tests/fixtures/print/input-and-paths-2.1.358.json exists, names the reference build, and `make docs-check` accepts it. A case that the harness cannot start is named in its `coverage`.
- [ ] AC2 Given the pipe without a client, then text input warns and goes on with the argument, and stream-json input ends with the recorded message and exit status. Verify: a test at the executable seam makes such a pipe.
- [ ] AC3 Given a user record with empty content after a reply, then no request ends on the assistant's message, and the run does what is recorded. Verify: a test reads the mock's log.
- [ ] AC4 Given `--debug-file=~/x.log`, `--debug-file ~/x.log`, `--settings=~/x.json` and `--settings ~/x.json`, then the file is the one in the home folder, and a name that only begins with `~`, such as `~backup.json`, stays as it is, unless the recording shows another rule. Verify: a test at the executable seam with a temporary home.
- [ ] AC5 Given `%TEMP%` with a short name on Windows, then the temporary root, the paths in a hook's input and the folder that a permission rule is matched against have the long name, and a rule that names the short path still matches as recorded. Verify: a test with a folder whose short name the volume gives; on a volume without short names the test says that it did not run.
- [ ] AC6 The ledger rows of R16, R17, R23 and R45 have the state `delivered` again with the new fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec against the mock Provider.

## Scope

Owns: print/input-and-paths.
Touches shared: the reading of `--settings`, whose precedence is f09-settings-and-policy/03's.
Out of scope: `--bg` with such a pipe (F12).

## Open questions

None.
