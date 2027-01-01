---
id: f06-sessions-and-history/24
type: story
title: "A Session that cannot be saved says so and goes on"
status: ready-for-agent
blocked_by: []
covers: [R1, R43]
areas: [sessions/save-failure]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: A Session that cannot be saved says so and goes on

## Outcome

When the journal cannot be written, the Turn goes on and the shell warns at the first failed save, with the reason or the folder. A print run warns that its transcript is not saved. A journal that another program holds for a moment loses nothing. Demo path: put a file where the project's folder belongs under `projects`, send a prompt, and read the warning and the reply.

## Why

Spec: f06-sessions-and-history R1, R43. Three entries of the reference's changelog ask for it:

- 2.1.354 shows the warning "at the first failed save" and "names the folder", for a broken link or a file in the `projects` folder.
- 2.1.340 added a warning "when `claude -p` can't save its transcript".
- 2.1.352, on Windows: history lost messages "when antivirus, backup or sync software briefly locked the transcript file".

Static reading, which the recordings confirm or correct:

- 2.1.337 warns at a high priority: `Transcript writes are failing (<reason> — <code>) · recent messages may not be saved for resume`. The reasons are `disk full` (ENOSPC), `read-only filesystem` (EROFS), `disk quota exceeded` (EDQUOT), `path too long` (ENAMETOOLONG) and `permission denied` (EACCES, EPERM). When the file was deleted it says `Transcript saving is off · new messages can't be resumed · /clear for a new session` (chunk-7efwbsvy.js).
- The strings of 2.1.358 hold those and two more: `Can't save conversation to ` and `Can't save this conversation `.

Ryuzi differs in three ways:

- A prompt whose record fails is not sent. Its row says `The Session could not be recorded: <why>`. The reference sends it, and behaviour follows the reference (product-parity/D3).
- A command's record that fails is dropped without a word (`record` in `apps/cli/src/adapters/input/tui/conversation.rs`).
- `append_bytes` in `crates/ryuzi-engine/src/adapters/output/journal/writer.rs` opens, writes and syncs once. A scanner that holds the file for a moment makes it fail.

One refusal stays. When another process owns the Session, nothing is sent and nothing is written (ADR 0010, as amended 2027-01-01).

## Interfaces

Consumes (exists at this ticket's base):
- The journal writer, its one-writer lock and the error that tells a lost lock from a failed write (existing).
- The shell's high-priority notices and the stderr lines of print mode (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358 and the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the cases below run, then they are recorded as tests/fixtures/sessions/session-not-saved-120x40.json and tests/fixtures/sessions/print-session-not-saved.json. The cases are (a) a file in the place of the project's folder under `projects`; (b) a link there whose target does not exist; (c) the journal made read-only after the first Turn; (d) the journal deleted after the first Turn; (e) print runs of (a) and (c) with the three output formats. Each case names the warning and the step that shows it, its colour, how long it stays, the requests, stdout, stderr, the exit status and the exit hint. Verify: manual: the fixtures exist, name the build, and `make docs-check` accepts them.
- [ ] AC2 Given the cases (a) and (b), when the first prompt is sent, then its request goes out, the reply is shown, and the warning of the recording shows at that first failed save with the folder's path. Verify: a test at the shell seam compares the rows and the requests.
- [ ] AC3 Given the cases (c) and (d), when more prompts are sent, then each is answered and the warning is the recorded one, with the product's name and command replaced (ADR 0003). Verify: a test at the shell seam compares the rows.
- [ ] AC4 Given case (e), when the run ends, then the warning is on the recorded stream in the recorded words, and stdout and the exit status are the recorded ones. Verify: a test at the executable seam compares the fixture for each output format.
- [ ] AC5 Given a journal that another program holds without sharing for 1 second, when a record is appended, then the append is tried again until it succeeds, the record is written once, and no warning shows. Verify: a test holds the file open with no sharing on a second thread and reads the journal afterwards.
- [ ] AC6 Given a journal that stays locked for longer, when it can be written again, then the records that failed are written before the next one, in their order, and a reopen sends the whole conversation. Verify: a test at the shell seam releases the file after two Turns and compares the next launch's request.
- [ ] AC7 Given a Session whose lock another live process took over, when a prompt is sent, then it is refused as today and no request goes out. Verify: the existing tests of the writer lock stay green, and a test at the shell seam counts the requests.
- [ ] AC8 Given the new tests, when the ledger is updated, then the row of R43 in `ledger.md` has the state `delivered` with them as proof and no gap, and the gap of R1 no longer names the locked file. Verify: `make docs-index` and `make docs-check` pass, and both rows are read.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40 against the mock Provider, with the profile's `projects` folder prepared by the test. The print cases run at AS1.

## Edge cases to pin

- A disk that is full, a quota and a read-only file system cannot be made by the harness. Their texts are static reading and are pinned by a unit test of the reason and its code.
- An Action whose start cannot be recorded still runs, as in the reference. The unknown outcome of ADR 0010 needs that record, so the warning is the only sign of it, and a reopen does not run the Action again.
- The retry ends after 2 seconds. That is Ryuzi's own number: the changelog gives none, and `REMOVAL_GRACE` uses it for a held output file.

## Scope

Owns: sessions/save-failure.
Touches shared: the Turn driver, which today ends a Turn when a record fails, and the notices of the shell (F02).
Out of scope: saving that the user turned off (15), a torn last record (02), a plugin that cannot be installed (F10), and the prompt history file.

## Hints (may be stale)

The refusal comes from `PromptFailure::Journal` in `crates/ryuzi-engine/src/application/driver.rs`. Tests that pin it today are in `apps/cli/src/adapters/input/tui/tests.rs` and `apps/cli/src/adapters/input/tui/tests/scheduled.rs`; they change to the warning.

## Open questions

None.
