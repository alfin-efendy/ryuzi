---
id: f06-sessions-and-history/13
type: story
title: "--rewind-files and --resume-session-at act on a Session"
status: ready-for-agent
blocked_by: []
covers: [R24, R25]
areas: [sessions/rewind-options]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: --rewind-files and --resume-session-at act on a Session

## Outcome

`--resume <id> --rewind-files <user-message-id>` restores the files to how they were at that user message and exits. `--resume <id> --resume-session-at <message id>` in print mode reopens the Session cut after that entry. `--resume-drops-turn <message id>` makes that print resume refuse when the discarded range holds more than the declared Turn. Demo path: run each against a seeded Session and compare stdout, stderr, the exit status, the files and the request with the fixtures.

## Why

Nothing records `--rewind-files`, `--resume-session-at` or `--resume-drops-turn`, and Ryuzi only parses them. Spec: f06-sessions-and-history R24, R25.

Static reading of the reference, which the recordings confirm or correct (chunk-jweyq8hm.js offsets 842290 to 854576 and 1157255):

- `--rewind-files` is a standalone operation that needs `--resume` and takes no prompt. The id must be the `uuid` of a user message of the Session. Success writes `Files rewound to state at message <id>` and exits 0.
- Its refusals are one stderr line each, with exit 1: `Error: --rewind-files requires --resume`, `Error: --rewind-files is a standalone operation and cannot be used with a prompt`, `Error: --rewind-files requires a user message UUID, but <id> is not a user message in this session` and `Error: Failed to rewind: <reason>`. A rewind that skips tracked paths adds `Warning: <n> tracked path was skipped: ...` or `paths were skipped`.
- `--resume-session-at <message id>` needs `--resume` (`Error: --resume-session-at requires --resume`) and counts only in print mode. An id that is no `uuid` of the Session gives `No message found with message.uuid of: <id>` and exit 1. Messages after the entry are dropped from the history that is sent.
- `--resume-drops-turn <message id>` needs `--resume-session-at` (`Error: --resume-drops-turn requires --resume-session-at`). When the discarded range holds anything not attributable to the declared Turn, the resume is refused with a message that ends `would discard entries not attributable to turn <id>: <reason>`, exit 1.
- File snapshots exist for a Session made in the shell, where checkpointing is on, or in print mode only when f08-actions-and-tools/18's switch asks for them. Ryuzi's shell takes them today. Its print mode does not.

## Interfaces

Consumes (exists at this ticket's base):
- Journal records that carry `uuid` and `parentUuid`, so that a user message and a chain entry have an id (existing).
- The shell's file snapshots and the restore that `/rewind` runs from them (existing, `tests/fixtures/sessions/rewind-files-120x40.json`).
- The hidden options, which Ryuzi parses and ignores (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `--rewind-files`, `--resume-session-at` and `--resume-drops-turn` are recorded as fixtures tests/fixtures/sessions/print-rewind-files.json and tests/fixtures/sessions/print-resume-session-at.json. The cases are (a) `--rewind-files` on a Session made in the shell with two edited files, with a valid user message id, an id that is no user message, no `--resume`, and a prompt; (b) `--resume-session-at` on a print Session with three Turns, with the id of a middle entry, an unknown id and no `--resume`; (c) `--resume-drops-turn` with the declared Turn exactly the discarded range, and with a range that holds more. The harness seeds the Session by an interactive launch and then runs print with `--resume`. Verify: manual: the fixtures exist and `make docs-check` accepts them, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given a Session made in the shell with edits to two files and the id of one of its user messages, when `--resume <id> --rewind-files <message id>` runs, then the files, stdout, stderr and exit status equal tests/fixtures/sessions/print-rewind-files.json. Each refusal of case (a) is one stderr line, exit 1, empty stdout, no request, and no change to the files or the journal. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given a print Session with three Turns, when `--resume <id> --resume-session-at <message id>` runs with a prompt, then the history that the request carries ends at that entry, and the later entries are not sent. Given `--resume-drops-turn` as well, then it runs when the declared Turn is the discarded range and is refused as tests/fixtures/sessions/print-resume-session-at.json records when it is not. Each refusal sends no request and changes no file. Verify: a test at the executable seam compares the fixtures, with the history compared by its messages.
- [ ] AC4 The ledger rows of R24 and R25 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run and `index.md` committed. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status, the files of the workspace and the Session journal, against the mock Provider.

## Edge cases to pin

- A refusal writes nothing before it (ADR 0045, spec "Behaviour, edge cases and errors").
- `--resume-session-at` outside print mode is ignored, as the reference ignores it.

## Scope

Owns: sessions/rewind-options.
Touches shared: the file snapshots and their restore (f08-actions-and-tools/18 builds the switches; the restore exists).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Hints (may be stale)

The hidden options are listed in `apps/cli/src/adapters/input/cli/hidden.rs`. The restore of the shell's snapshots is in `crates/ryuzi-engine/src/adapters/output/journal/backups.rs`.

## Open questions

None.
