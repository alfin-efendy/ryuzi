---
id: f08-actions-and-tools/31
type: story
title: "Long Bash output keeps to the reference's limits"
status: ready-for-agent
blocked_by: []
covers: [R3]
areas: [bash/output-limit]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: Long Bash output keeps to the reference's limits

## Outcome

A command's long output is cut where `bashOutputMaxChars` says, saved to its file and previewed, its file stops growing at a limit, and a command that floods its output is ended. Demo path: set `bashOutputMaxChars` to 5000, print 20,000 characters in a print run, and compare the preview with the recording.

## Why

Ryuzi's limit is fixed at 30,000 UTF-16 units. It reads neither `BASH_MAX_OUTPUT_LENGTH` nor `bashOutputMaxChars`, and it saves everything a command prints. Spec: f08-actions-and-tools R3.

Static reading of 2.1.337, which the recording confirms or corrects:

- `bashOutputMaxChars` is clamped to 4000 to 128000. `BASH_MAX_OUTPUT_LENGTH` alone does not move the inline limit and only sizes the window for reading the saved output back (`chunk-w5hzhzjk.js`, the description of `bashOutputMaxChars`).
- The limit counts bytes where Ryuzi counts UTF-16 units. They differ for text other than ASCII.
- The saved file stops at 64 MB, and a command is ended at 5 GB of output (`chunk-apeq4vjx.js`, `chunk-7667f2b3.js`).
- `CLAUDE_CODE_BASH_OUTPUT_AUDIENCE_NOTE` adds a note to a long output in the shell that says who sees it (`chunk-apeq4vjx.js`, `bash_output_audience_note`).

2.1.354 mended that the Model was not told when a cut output could not be saved. Ryuzi tells it already (`unsaved` in `crates/ryuzi-engine/src/application/tools/bash.rs`), so this stays as a guard.

Names, by [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md): `BASH_MAX_OUTPUT_LENGTH` and the setting keep their names. The audience variable becomes `RYUZI_BASH_OUTPUT_AUDIENCE_NOTE`.

## Interfaces

Consumes (exists at this ticket's base):
- The constant `OUTPUT_LIMIT` and the preview of a saved output in `crates/ryuzi-engine/src/application/tools/bash.rs` (existing).
- The file that holds a long output while the command runs (`crates/ryuzi-engine/src/adapters/output/tools/printed.rs`, existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/authorization/bash-output-limit-print.json: an output over 30,000 characters with `bashOutputMaxChars` unset and at 3000, 5000 and 200000 in the user settings, with `BASH_MAX_OUTPUT_LENGTH` at 5000 alone and beside the setting, and an output of three-byte characters on both sides of the limit. One case in the shell holds the audience variable unset, true and false. Each case records the result text, the saved file and its size, the stream record and the request. A command that really runs is recorded outside the harness sandbox, as `TASK-HEADER.md` describes. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given `bashOutputMaxChars`, then the limit, the preview and the saved file equal the recording, for the result, the stream record, a PostToolUse hook's input and a command typed in shell mode. Given `BASH_MAX_OUTPUT_LENGTH` alone, then the result equals the recording. Verify: a test at the print seam compares the fixture, and one at the shell seam types a command.
- [ ] AC3 Given an output of characters other than ASCII, then it is cut where the recording cuts it. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given a command that prints without end, then its file stops growing at 64 MB and the command is ended at 5 GB, by the source. Verify: a unit test of the running output with both limits set small.
- [ ] AC5 Given `RYUZI_BASH_OUTPUT_AUDIENCE_NOTE`, then the note is there or not as recorded, in Ryuzi's own words with its facts (ADR 0025, ADR 0079). Verify: a test at the shell seam reads the request.
- [ ] AC6 Given an output that cannot be saved, then the Model is told that it was cut and not saved. Verify: a test with a results folder that cannot be written.
- [ ] AC7 The ledger row of R3 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, and the shell in a pseudo-console at 120x40 with keys in, and the cell grid, the requests and the Session journal out.

## Scope

Owns: bash/output-limit.
Touches shared: the running output of a command, which 30 also reads.
Out of scope: timeouts and moves to the background (02), a background task's output (`taskOutputMaxChars`, F12) and a tool server's result (F11).

## Open questions

None.
