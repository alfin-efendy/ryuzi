---
id: f12-background-and-delegated-work/17
type: story
title: "agents --json, logs and stop work on background Sessions"
status: ready-for-agent
blocked_by: [16]
covers: [R41, R43, R45]
areas: [background-commands]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: agents --json, logs and stop work on background Sessions

## Outcome

R41, R43 and R45 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: start a background Session with `--bg`, run `agents --json`, `logs <short>` and `stop <short>` against it, and read the list, the replayed screen and `stopped <short>`.

## Why

The open work of R41, R43 and R45. Spec: f12-background-and-delegated-work R41, R43, R45. The idle exit of the service (R40) can only be seen after a `stop`, so this ticket proves it.

In every message below the reference's `claude` is Ryuzi's `ryuzi` (ADR 0003), and `CLAUDE_CODE_DISABLE_AGENT_VIEW` is `RYUZI_DISABLE_AGENT_VIEW` (ADR 0004, delivered by 21).

## Interfaces

Consumes (exists at this ticket's base):
- The command-line parser (existing).
- `A background Session is a Session whose process the background service starts, owns and restarts` (from 16)
- `A record in the profile per background Session` (from 16)
- `The first background launch in a profile starts the service as a process that outlives the client` (from 16)
- `The ADR of ticket 16, which names the service's lock, log, pipes and records` (from 16)
Produces (exact, because 18, 19, 23 and 24 build on it):
- `A client can ask the service for the list of its Sessions, for the screen of one, and to stop one`
- `agents --json` prints a JSON array indented by two spaces and a line feed, sorted by startedAt ascending
- `ledger rows R41, R43, R45 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given output piped, when `agents` runs, then stdout is empty, the exit status is 1, and stderr is `'ryuzi agents' requires an interactive terminal (output is piped or redirected) — use 'ryuzi agents --json' for a machine-readable list.` and a line feed, with and without a Session running. Verify: an AS4 test, against `expected.agentsPiped` of `tests/fixtures/background/agents-list-piped.json`.
- [ ] AC2 Given no Session, when `agents --json` runs, and when `agents --json --all` runs, then stdout is `[]` and a line feed, stderr is empty and the exit status is 0. Verify: an AS4 test, against `expected.noSession`.
- [ ] AC3 Given a background Session started with `--bg "Say hello."`, then `agents --json` lists one object with exactly the keys `pid`, `id` (the short id), `cwd`, `kind` (`background`), `startedAt` (milliseconds), `sessionId`, `name` (the prompt, `Say hello.`), `status` and `state`; during its Turn `status` is `busy` and `state` is `working`, and after the Turn `status` is `idle` and `state` is `working`. Given `--bg` without a prompt, `name` is the short id, `status` is `idle` and `state` is `blocked`. `--all` gives the same entry. Verify: an AS4 test with a held mock reply, against `expected.running` and `expected.idleWithoutPrompt`.
- [ ] AC4 Given a Session that `stop` has stopped, then `agents --json` is `[]`, and `agents --json --all` lists one entry without `pid` and `status`, with `startedAt` the Session's creation time and `state` `stopped`; the entry stays after the service has exited. Verify: an AS4 test, against `expected.stopped`.
- [ ] AC5 Given a Session whose process was killed from outside, then until the service has started it again its entry has no `pid` and no `status` and `state` `working`, with and without `--all`; afterwards it has the new `pid`, `status` `idle` and the new `startedAt`. Verify: an AS4 test, against `expected.exitedOnItsOwn` and `expected.afterRestart` of the same fixture.
- [ ] AC6 Given Sessions started in two directories, when `agents --json --cwd <path>` runs, then it lists the Sessions whose working directory is `<path>` or lies inside it, and no other (the reference resolves the path and keeps a Session when its relative path does not start with `..`: `chunk-2jcy6e18.js`). Verify: an AS4 test against a new recording tests/fixtures/background/agents-cwd-piped.json, which this ticket adds, because `agents-list-piped.json` does not cover `--cwd`.
- [ ] AC7 Given a running interactive Session of the profile, when `agents --json` runs, then it also lists that Session as an object with `pid`, `cwd`, `kind` `interactive`, `startedAt`, `sessionId`, `name` and `status`, and without `id` and `state` (source: `chunk-2jcy6e18.js`). Verify: an AS4 test against a new recording tests/fixtures/background/agents-interactive-json.json, which this ticket adds, because the existing recording does not cover interactive Sessions.
- [ ] AC8 Given a background Session with one finished Turn, when `logs <short>` runs, then the exit status is 0, stderr is empty, and stdout, played into a terminal emulator of the Session's size (200 columns by 50 rows for a Session that no client has resized), shows the rows the Session's own screen shows at that moment; the replay uses 24-bit colour codes (`ESC[38;2;<r>;<g>;<b>m`) although `NO_COLOR` is set. Verify: an AS4 test that reads the Session's own screen and compares the cells, against `expected.afterTurn` of `tests/fixtures/background/logs-piped.json`. The recorded text of the banner, the model line and the footer is the reference's own: the rows compare with what Ryuzi's shell draws (ADR 0003 for identity, ADR 0025 for the mode footer).
- [ ] AC9 Given a Session named `c12 probe greeting`, then `logs <first 4 characters of the short id>` shows the same screen; `logs greeting` shows it and writes `Session <short> · c12 probe greeting` to stderr; `logs hello`, a word of the prompt that is not part of the name, exits 1 with stderr `No session name matches 'hello'.` and a line feed, `The task text of 1 session has it:`, `  <short>  c12 probe greeting` and `Use the id, or a session name.`; `logs abc12345` exits 1 with `No session matching 'abc12345'. Run 'ryuzi agents' to list running sessions.`; and `logs` alone exits 1 with `Usage: ryuzi logs <id|name>`. Verify: an AS4 test, against `expected.byPrefix`, `expected.byName`, `expected.wordOfThePrompt` and `negativePaths` of the same fixture.
- [ ] AC10 Given a stopped Session, when `logs <short>` runs while the service runs, then the exit status is 1, stdout is empty, and stderr begins `Couldn't read logs for <short> — session not found — it may have already ended`; and after the service has exited, stderr begins `Couldn't read logs for <short> — ` and names the cause in Ryuzi's own words (the reference prints its pipe name). Verify: an AS4 test, against `expected.afterStop.logs` of `tests/fixtures/background/stop-and-kill.json`.
- [ ] AC11 Given a running Session, when `stop <short>` runs (and when `kill <short>` runs), then stdout is `stopped <short>` and a line feed, stderr is empty, the exit status is 0, and the Session's process tree has ended by the time the command returns or within one second after it (the reference's measured 23 to 65 ms; one second is the test's bound); the Session record and the journal are kept. A second `stop` prints the same and starts no process. Verify: an AS4 test that reads process exits by recorded process id, against `expected.stop`, `expected.kill` and `expected.stopAgain` of `tests/fixtures/background/stop-and-kill.json`.
- [ ] AC12 Given no Session `abc12345`, when `stop abc12345` runs (and `kill abc12345`), then stdout is empty, the exit status is 1 and stderr is `No session matching 'abc12345'. Run 'ryuzi agents' to list running sessions.`; `stop` alone exits 1 with `Usage: ryuzi stop <id>`. Given a stop that the service cannot confirm, the command does not print `stopped` and exits 1. Verify: an AS4 test, against `negativePaths` of the same fixture, and a test with a service that never confirms (spec, "Behaviour, edge cases and errors").
- [ ] AC13 Given the last Session settled by `stop`, then the service exits 5 seconds later, removes its lock, and the next `--bg` starts a new service and prints `Starting background service…` again; `agents --json` and `logs` run in between do not delay the exit. Verify: an AS4 test with a controllable clock, against `expected.stop.service` of the same fixture.
- [ ] AC14 The ledger rows of R41 and R45 name their new proof and are `delivered`; the row of R43 names its proof and is `partial`, with a gap that names the `logs` message after `rm` (23 delivers it); the row of R40 adds the proof of the idle exit and keeps the state that 16 gave it. Verify: `make docs-check` prints no failure for the family's `ledger.md`, and `make docs-index` leaves `index.md` unchanged afterwards.

## Test seam

The family spec's Testing decisions: an AS4 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change. The test uses `RYUZI_CONFIG_DIR` in a temporary folder and ends only the processes it recorded by id. By ADR 0025 the prose the Provider receives is not compared here.

Guards, true today and kept: no command of this ticket writes a request to the Provider.

## Edge cases to pin

- `agents --json --bogus` exits 1 with `error: unknown option '--bogus'` (`negativePaths[1]` of `agents-list-piped.json`).
- A `stop` of a Session that is waiting at a permission prompt ends it without running the prompted call.

## Scope

Owns: background-commands, and the state and proof of the ledger rows of R41, R43 and R45, and the proof of the idle exit in the row of R40.
Touches shared: the ledger row of R40 (its proof grows); the interactive shell's start-up (it registers its Session for AC7).
Out of scope: the agent view on a terminal (19), `attach` (18), `rm` (23), the disable switch (21), a Session's name from the label request (21).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/agents-list-piped.json`, `tests/fixtures/background/logs-piped.json`, `tests/fixtures/background/stop-and-kill.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
