---
id: f12-background-and-delegated-work/111
type: story
title: "Background commands take the full Session ID and restart an old version"
status: ready-for-agent
blocked_by: []
covers: [R42, R43, R44, R45, R48]
areas: [sessions/lookup]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 111: Background commands take the full Session ID and restart an old version

## Outcome

`attach`, `logs`, `stop`, `respawn` and `rm` find a background Session by the whole ID that `/status` shows, and a Session that still runs an older Ryuzi says which command restarts it. Demo path: copy the Session ID from `/status` and run `ryuzi stop <id>`.

## Why

Spec: f12-background-and-delegated-work R42, R43, R44, R45, R48.

- 2.1.354: "Fixed `claude stop`, `attach`, `logs`, `respawn` and `rm` not accepting the full session ID that `/status` shows". Ryuzi looks for short IDs that start with the text, so a whole ID of 36 characters matches none (`matching` in `crates/ryuzi-engine/src/domain/background.rs`).
- 2.1.349: background Sessions and the agent view "now name the `claude respawn` command" that applies an update, and 2.1.346 adds it to "the error for an outdated session". Ryuzi's service and its workers know their version, and nothing compares it.
- 2.1.340: "Fixed `claude respawn --all` repeating shell commands that had already run, and leaving finished background sessions on the old version after an update". Ryuzi's `--all` leaves out every job that reads as ended (`read_as_ended`), also one whose process still runs.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when each of the five commands gets the full ID of a running and of a stopped Session, the full ID of no Session and one in capital letters, and when a Session was started by 2.1.337 and is listed, opened and attached by 2.1.358, and when `respawn --all` runs beside a finished Session and one that ran a shell command, then the output, the status and the jobs are recorded. Verify: the new fixtures tests/fixtures/background/full-session-id-piped.json and tests/fixtures/background/respawn-old-version.json exist and name 2.1.358. When the harness cannot keep both versions in one profile, the fixture says so and the strings of 2.1.358 count.
- [ ] AC2 Given the full ID of a background Session, then `attach`, `logs`, `stop`, `kill`, `respawn` and `rm` act on it as on its short ID, also where the conversation was changed by `/clear` and the ID is that of the job's Session. Verify: a test per command.
- [ ] AC3 Given a full ID of no background Session, then each command answers with its own recorded message, as `No session matching '<id>'`, with status 1, and starts no service. Verify: a test per command compares the fixture.
- [ ] AC4 Given a Session whose process runs another version of Ryuzi than the Client, then the agent view and `attach` say so and name `ryuzi respawn <id>` with its short ID, in the recorded places. Verify: tests with a job whose recorded version is changed.
- [ ] AC5 Given `respawn --all`, then a Session that has finished and whose process still runs starts again on the current version and keeps its state. One without a process is left alone. Verify: a test with a finished Session that the service holds.
- [ ] AC6 Given a Session that was started with a shell command, when it is restarted, then the command does not run a second time. 112 and 120 build such a Session. When neither has landed, the gap of R48 names this case, and the first of the two that lands adds the test. Verify: a test counts the lines that the command writes to a file, or the ledger row is read.
- [ ] AC7 The ledger rows of R42, R43, R44, R45 and R48 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS4 and AS5 of the root spec: background Sessions in a temporary profile and repository, seen through the executable, the jobs and the processes.

## Edge cases to pin

- A full ID whose first eight characters are another Session's short ID: only the whole one counts.
- The full ID of a conversation that `/clear` began in the background Session: as recorded.

## Scope

Owns: sessions/lookup.
Touches shared: `crates/ryuzi-engine/src/domain/background.rs` and `apps/cli/src/adapters/input/cli/background.rs`.
Out of scope: `rm`, its worktree rules and consents (123); starting a Session with a shell command (120); finding a Session by its name, which exists.

## Open questions

None.
