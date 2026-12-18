---
id: f12-background-and-delegated-work/19
type: story
title: "The agent view and respawn manage background Sessions"
status: ready-for-agent
blocked_by: [17, 05]
covers: [R42, R48]
areas: [background-agent-view]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: The agent view and respawn manage background Sessions

## Outcome

R42 and R48 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: with one background Session running, open `agents` on a terminal at 120x40 and read its row. Dispatch a second Session from the view with a prompt and read its row. Then run `respawn --all` and see both Sessions running again under new processes.

## Why

The open work of R42 and R48. Spec: f12-background-and-delegated-work R42, R48. Neither command has a recording yet: the first work of this ticket is to record the reference.
In every message below the reference's `claude` is Ryuzi's `ryuzi` (ADR 0003).

## Interfaces

Consumes (exists at this ticket's base):
- `A client can ask the service for the list of its Sessions, for the screen of one, and to stop one` (from 17)
- `agents --json` prints a JSON array indented by two spaces and a line feed, sorted by startedAt ascending (from 17)
- `ledger rows R14, R15 of the family are delivered` (from 05); the agent view's `--agent` option names the agent that a dispatched Session runs as.
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R42, R48 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given a trusted repository, a temporary profile and one background Session that has finished a Turn, when `agents` runs on a terminal of 120 columns by 40 rows, then the terminal switches to the alternate buffer and the screen shows that Session's row with its name, its state and its age, as the new recording tests/fixtures/background/agent-view-120x40.json shows; and Esc or Ctrl+C closes the view with the exit status the recording shows. Verify: an AS2 test on conhost (ADR 0001) against the new recording, which compares cells (rows, title, buffer, footer).
- [ ] AC2 Given the open view, when a prompt is typed and dispatched, then a new background Session starts in the view's working directory with that prompt as its first Turn, its row appears in the view, `agents --json` lists it with `kind` `background`, and the mock receives one request for that prompt. Verify: the same AS2 test and an AS4 read of `agents --json`, against `agent-view-120x40.json`.
- [ ] AC3 Given the view started with `--model <m>`, `--effort <level>`, `--permission-mode <mode>`, `--agent <agent>`, `--settings <file-or-json>`, `--mcp-config <config>` with `--strict-mcp-config`, `--add-dir <dir>` and `--restricted`, when a Session is dispatched from it, then that Session carries each option: the first Provider request carries the Model, the effort and the agent's system prompt facts, the Session starts in the permission mode given (`default` when the option is absent), the settings and the tool server list are those given, and the extra directory is reachable. Given `--dangerously-skip-permissions`, the Session starts in `bypassPermissions`. Given `--allow-dangerously-skip-permissions` alone, the Session starts in `default` and cycling reaches `bypassPermissions`. Verify: an AS4 test with the mock Provider, one case per option, reading the first request, the Session record and the shell's mode footer; the reference's expectations are those of a new recording tests/fixtures/background/agent-view-options-120x40.json. By ADR 0025 the system prompt is compared by the facts it carries (the agent's name and tool restrictions), not by text.
- [ ] AC4 Given `agents --cwd <path>` on a terminal, then the view lists only the Sessions that the same filter lists in `agents --json --cwd <path>` (17). Verify: an AS2 test against `agent-view-120x40.json`.
- [ ] AC5 Given two running background Sessions, when `respawn <short>` runs, then stdout and the exit status are those of a new recording tests/fixtures/background/respawn-piped.json; the named Session's process is replaced (a new `pid` and `startedAt` in `agents --json`), its Session id, its name and its journal are unchanged, and the other Session keeps its `pid`. The restart makes no Provider request. Verify: an AS4 test against the recording.
- [ ] AC6 Given the same, when `respawn --all` runs, then both Sessions get new processes under the same Session ids, the output is that of the recording, and the exit status is 0. Verify: an AS4 test against the recording.
- [ ] AC7 Given no running Session, when `respawn --all` runs, and when `respawn abc12345` runs for an id no Session has, then the output and the exit status are those of the recording (the second is an error that names the id, in the pattern of `stop`, 17). Verify: an AS4 test against the recording.
- [ ] AC8 Given a Session that is in the middle of a Turn, when `respawn <short>` runs, then the result is what the recording shows (waits for the Turn, interrupts it, or refuses), and the journal has no half-written record afterwards. Verify: an AS4 test with a held mock reply, against the recording.
- [ ] AC9 The ledger rows of R42 and R48 name their new proof and carry the state the root rules give for what the recordings cover; a part that no recording could show is named in the row as a gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`, and `make docs-index` leaves `index.md` unchanged afterwards.

## Test seam

AC1, AC2 and AC4: an AS2 test on conhost (the agent view is an interactive screen). AC3 and AC5 to AC8: an AS4 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change; the test sets `RYUZI_CONFIG_DIR` to a temporary folder and ends only the processes it recorded by id. By ADR 0025 the system prompt and tool descriptions are not compared verbatim.

Guards, true today and kept: `agents --json` and `logs` keep working while the view is open.

## Edge cases to pin

- A Session that dies while the view shows it: its row changes state as the recording shows, and the view stays open.
- `respawn` of a stopped Session: output as the recording shows, and no process starts.

## Scope

Owns: background-agent-view, and the state and proof of the ledger rows of R42 and R48.
Touches shared: the command-line parser (`agents` options, `respawn`); the service's list of requests (restart).
Out of scope: the disable switch `RYUZI_DISABLE_AGENT_VIEW` (21); the keybinding actions (F02); the footer hint `← for agents` (draws once the view exists, ADR 0025 consequences); `attach` from a row (18); worktree removal by `rm` (23).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first, through the harness of `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`: tty `launches` with `argv` `["agents"]` and `input` steps; print `argv` for the piped cases. `tests/fixtures/background/agents-command-with-project-agent-120x40.json` records the `/agents` slash command, not the view.
- Source: the options are in `chunk-sk23fbq3.js` (`agents`, `--permission-mode` and the lines around it, and `respawn`), the handler in `chunk-6cmfpxzf.js`.
- If a part of the view cannot be reached by the harness (a key the driver cannot send), stop at the part that can, name the rest as a gap in the ledger row, and report it.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
