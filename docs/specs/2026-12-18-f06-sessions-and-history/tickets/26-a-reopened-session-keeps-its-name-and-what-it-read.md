---
id: f06-sessions-and-history/26
type: story
title: "A reopened Session keeps its name, its history and what it has read"
status: ready-for-agent
blocked_by: []
covers: [R2, R3, R4, R17]
areas: [sessions/reopen-faults]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: A reopened Session keeps its name, its history and what it has read

## Outcome

A reopened Session has the name it was given, sends every earlier message, lets the Model edit a file it had read before, and never waits for a git that does not answer. Demo path: read a notebook with `-p`, resume the Session with `-p`, edit the notebook, and see the edit made without a second read.

## Why

The reference fixed these faults after 2.1.337, and a fault is not copied (ADR 0103). Ryuzi's code was read for each. Spec: f06-sessions-and-history R2, R3, R4, R17.

- **The name** (2.1.348: a rename "sometimes reverting to the old name", and background Sessions "renamed after their first turn"). The picker reads a name from the first and the last 65536 bytes of the journal (`picker_choice` in `crates/ryuzi-engine/src/adapters/output/journal/projects.rs`). A name given in the middle of a longer Session is in neither part, so the row falls back to an older title or to the last prompt. Ryuzi writes `custom-title.json` beside the journal and reads it nowhere. A background Session takes the name that its service gives it in place of its title after the first Turn (`apps/cli/src/adapters/input/tui/conversation/job.rs`).
- **What was read** (2.1.341: a resumed Session was "refusing edits to files that hadn't changed"). Ryuzi knows what a Session has read only while its process runs. After a reopen `NotebookEdit` refuses a notebook that the Session had read, and so do `Write` and `Edit` for a file outside the working directories, with `File has not been read yet. Read it first before writing to it.`
- **Earlier messages** (2.1.341 and 2.1.352: a resume lost the conversation, "for example after an empty message or a background job's report"). No test of Ryuzi reopens such a journal.
- **One row for one conversation** (2.1.347: `/resume` listed "a stopped background conversation twice"). Ryuzi hands a conversation to the background as a copy, and both journals stay in the project's list.
- **git** (2.1.340: the program hung "when git doesn't respond, such as when you quit, resume a session or use a worktree"). `status` in `crates/ryuzi-engine/src/adapters/output/git.rs` runs its git commands without a time limit before the first request.

## Interfaces

Consumes (exists at this ticket's base):
- The journal's records of each `Read`, `Write` and `Edit` with their results, and the hash that a running Ryuzi keeps of what the Session last saw of a file (existing).
- `unattended::run`, which ends a git process after a limit (existing).
- The background copy of a conversation and its job (existing, ADR 0089).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358 and the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the cases below run, then they are recorded as tests/fixtures/sessions/reopen-keeps-state-120x40.json. The cases are (a) a Session that is renamed between two Turns whose replies hold 100000 characters each, then the picker and `--resume <name> -p`; (b) a print Session that reads a notebook, resumed with `-p` for a `NotebookEdit`, once with the notebook unchanged and once changed in between; (c) a stream-json Session with a record of one blank text, and one in which a background command reports its end, each resumed with `-p`; (d) a conversation moved to the background, stopped, and then the list of `/resume`; (e) a background Session with a title, before and after its first Turn. The background command of (c) is marked "To be run outside the sandbox". Verify: manual: the fixture exists, names the build, and `make docs-check` accepts it.
- [ ] AC2 Given case (a), when the picker opens or print resumes by the name, then the given name is found, however long the journal is. Given case (e), then the background Session keeps or takes its name as recorded. Verify: a test at the shell seam and one at the executable seam compare the fixture.
- [ ] AC3 Given case (b), when the notebook is unchanged since the earlier launch read it, then the edit is made without another `Read`. When it has changed, the call is refused with the recorded text. Verify: a test at the executable seam compares both, and a unit test does the same for a `Write` outside the working directories.
- [ ] AC4 Given case (c), when the Session is resumed, then the request holds every earlier prompt and reply in order. Verify: a test at the executable seam compares the request's messages.
- [ ] AC5 Given case (d), when `/resume` opens, then the conversation is listed as often as the recording lists it, and its row opens the copy that holds the latest messages. Verify: a test at the shell seam compares the rows.
- [ ] AC6 Given a `git.exe` on the path that never answers, when a Session starts, is resumed and is left, and when a worktree is entered, then no step waits longer than 5 seconds for it, the request goes without the git reminder, and no git process is left. Verify: a test at the executable seam with a stub that sleeps.
- [ ] AC7 Given the new tests, when the ledger is updated, then the gaps of R3, R4 and R17 in `ledger.md` no longer name these points and their proof names the tests. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

The executable at AS1 of the root spec for the print cases and the shell at AS2 for the picker and the background cases, against the mock Provider.

## Edge cases to pin

- The 5 seconds of AC6 are Ryuzi's own number. The changelog gives none, and `REFRESH_LIMIT` uses it for the fetch before a worktree. That fetch keeps its own limits.
- A read that a compaction removed from the history does not count as read, except for the files that the compaction attached.
- An Action that a killed Session had started is told as unknown and never runs again, which `print_reopens_a_killed_action_with_its_outcome_unknown_and_never_runs_it_again` pins. This is a guard (2.1.349).

## Scope

Owns: sessions/reopen-faults.
Touches shared: the read state of the file tools (F08), the git reminder (f07/R21) and the background job's name (F12).
Out of scope: torn records (02), file backups (23), a journal that cannot be written (24), naming itself (09), and an old copy of a desktop conversation, which needs the vendor's desktop app.

## Open questions

None.
