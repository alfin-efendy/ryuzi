---
id: f05-turns-and-streaming/22
type: story
title: "The silent-turn reminder follows the recorded count and variables"
status: ready-for-agent
blocked_by: []
covers: [R35]
areas: [turn/silent-reminder]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: The silent-turn reminder follows the recorded count and variables

## Outcome

During a Turn of silent tool calls Ryuzi adds the silent-turn reminder after the recorded number of replies, and the silent-turn variables set it. Demo path: run the new tests and see each recorded request pass.

## Why

Two fixtures record the case, and Ryuzi adds no reminder. Spec: f05-turns-and-streaming R35.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the variants `stp-read` and `stp-glob` of `tests/fixtures/print/silent-tools.json`, when a Turn runs eight silent `Read` or `Glob` replies (replies with a tool call and no text), then request 6, the one after the fifth silent reply, carries one reminder as a new message of role `system`, with one `text` block and `cache_control` `ephemeral`, directly after the fifth tool result (message 12 in the recording), and requests 7 to 9 carry it as a plain string with no `cache_control`. Given `tests/fixtures/terminal/silent-tools-120x40.json`, when each of its two Turns runs silent `Read` replies, then each Turn adds one reminder after its own fifth silent reply: request 16 carries the first at message 12 and adds the second at message 29, request 17 carries both as plain strings, and the transcript rows equal the two settled snapshots. Verify: a test at the executable seam and one at the interactive seam compare the fixtures.
- [ ] AC2 The reference's behaviour for each of the four silent-turn variables is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: `CLAUDE_CODE_SILENT_TURN_REMINDER` on and off, `CLAUDE_CODE_SILENT_TURN_REMINDER_TURNS` set to a value, to 1, to 0 and to a non-number, `CLAUDE_CODE_SILENT_TURN_REMINDER_SECONDS` set to a value, to 0 and to a non-number, and `CLAUDE_CODE_SILENT_TURN_REMINDER_TEXT` set to a text. The fixture records the number of silent replies after which the reminder is added, the seconds after which the timed one is added, whether any is added, and the text carried. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 Given each recorded case of AC2, when Ryuzi runs it with the variable under its Ryuzi name (`RYUZI_SILENT_TURN_REMINDER`, `RYUZI_SILENT_TURN_REMINDER_TURNS`, `RYUZI_SILENT_TURN_REMINDER_SECONDS` or `RYUZI_SILENT_TURN_REMINDER_TEXT`, by ADR 0004), then the requests that carry a reminder, their position and the number of requests equal the recording, and a text set by `RYUZI_SILENT_TURN_REMINDER_TEXT` appears in the reminder as set, byte for byte. Verify: a test at the executable seam compares the fixtures, and none of the tests sets a `CLAUDE_CODE_` name.
- [ ] AC4 The ledger row of R35 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC5 The text that the default reminder carries tells the Model two facts: that the user has not heard from it for a while, and that it should keep the user updated when there is something to tell, such as a finding or a change of plan. Its words are Ryuzi's own (ADR 0025), so the tests of AC1 and AC3 compare the position, role and marker verbatim and these two facts by the text, and do not compare the recorded lengths of the comparator's own prose (`systemLengths`, `environmentLength`, `toolDescriptionLengths`, the 580-character reminder and the 139-character update). Verify: a unit test at the request builder asserts the two facts in the text, and the review of the diff finds no copy of the reference's sentence.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`. The recordings set `CLAUDE_CODE_DISABLE_CLAUDE_MDS`, which Ryuzi's tests set as `RYUZI_DISABLE_AGENTS_MDS` (ADR 0004, ADR 0026), and their argv names `--model claude-opus-5-5`.

Guards that already hold and are not criteria: the variants `stp-batch` (four `Read` calls in each of two replies) and `stp-text` (progress text before the fourth call) add no reminder through eight results, and all four variants end with `num_turns` 9, no permission denial, empty stderr and exit 0.

## Edge cases to pin

- A reply that has text before its tool call is not silent, and no reminder follows it (`stp-text`).
- The count restarts with each Turn (the interactive recording).

## Scope

Owns: turn/silent-reminder.
Touches shared: the request builder (one reminder).
Out of scope: the content of other reminders (F07).

## Hints (may be stale)

The reference names the variables in chunk-apeq4vjx.js: the switch, the number of silent replies after which the reminder is added (5 when nothing sets it), the seconds of the timed reminder, and the text. It reads the text variable first and falls back to its built-in text. The recording harness has no system ripgrep, so a new recording uses `Read` calls, not `Glob`.

## Open questions

None.
