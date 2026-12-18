---
id: f12-background-and-delegated-work/18
type: story
title: "attach and --bg --resume reach a held conversation"
status: ready-for-agent
blocked_by: [16, 17]
covers: [R44, R47]
areas: [background-attach]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: attach and --bg --resume reach a held conversation

## Outcome

R44 and R47 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: start a background Session, run `attach <short>` in a terminal at 120x40, type a prompt, press Ctrl+Z and see the Session still running with `agents --json`. Then `stop` it, run `attach <short>` again and read `Waking session <short>…`. Then continue a finished conversation with `--bg --resume <session-id>`.

## Why

The open work of R44 and R47. Spec: f12-background-and-delegated-work R44, R47. The spec's Constraints and "Detached work: owner and observers" of the root spec apply: one writer per Session, and a second writer is refused.

In every message below the reference's `claude` is Ryuzi's `ryuzi` (ADR 0003).

## Interfaces

Consumes (exists at this ticket's base):
- `A background Session is a Session whose process the background service starts, owns and restarts` (from 16)
- `A launch request from a client to the service` (from 16)
- `The ADR of ticket 16, which names the service's lock, log, pipes and records` (from 16)
- `A client can ask the service for the list of its Sessions, for the screen of one, and to stop one` (from 17)
- `--resume` and `--fork-session` of the command line, and the Session journal's fork (existing, F06's).
Produces (exact, because 20 builds on it):
- `A client can ask the service to attach it to a Session, to resize the Session's pseudo terminal, and to wake a stopped Session from its journal`
- `--bg --resume <session-id> [prompt]` continues the conversation under its own id, or starts a copy with a note on stderr
- `ledger rows R44, R47 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given a background Session with one finished Turn and a terminal of 120 columns by 40 rows, when `attach <short>` runs, then the terminal switches to the alternate buffer, the Session's pseudo terminal takes the size 120x40, and the screen shows the Session's own conversation rows (`❯ Say hello.` and the reply) as the Session's shell draws them at 120x40. Verify: an AS2 test on conhost (ADR 0001) against `launches[0]` of `tests/fixtures/background/attach-120x40.json`. The reference's banner, model line and footer rows are its own: they compare with what Ryuzi's shell draws (ADR 0003, ADR 0025).
- [ ] AC2 Given the attached client of AC1, when a prompt is typed and Enter is pressed, then the Session runs it as a Turn of the same Session: the mock receives one request, and the Session's journal gains the Turn under the same Session id. Verify: the same AS2 test, `launches[0]` step 3, and a journal read.
- [ ] AC3 Given the attached client, when Ctrl+Z is pressed, then the client exits with status 0, the main screen is back, and the Session keeps running: `agents --json` shows it with `status` `idle`. Given instead the client's console is closed during a Turn, then the Session completes the Turn unattended and the journal holds the reply. Verify: the same AS2 test, `launches[0]` and `launches[1]`.
- [ ] AC4 Given a Session that `stop` has stopped, when `attach <short>` runs, then row 0 of the main screen reads `Waking session <short>…` before the alternate buffer opens; a new Session process continues the journal under the same Session id (`agents --json` shows a new `pid`, `status` `idle`, `state` `working`); the screen shows the whole conversation; and the mock receives no request. Pressing Ctrl+Z then exits with status 0 and the main screen shows the same row. Verify: an AS2 test, against `launches[2]` of the same fixture.
- [ ] AC5 Given output piped, when `attach abc12345` runs and no such Session exists, then the exit status is 1, stdout is empty and stderr is `No session matching 'abc12345'. Run 'ryuzi agents' to list running sessions.`; `attach` alone exits 1 with `Usage: ryuzi attach <id|name>`. Verify: an AS4 test, against `negativePaths` of the same fixture.
- [ ] AC6 Given a client attached to a Session, when a second client runs `attach` for the same Session, then what happens is what a new recording tests/fixtures/background/attach-two-clients-120x40.json shows, and the Session's journal never has two writers. Verify: an AS2 test against the new recording, and an AS4 test that reads the journal's lock (root spec, "Detached work": a second writer is refused).
- [ ] AC7 Given a finished conversation `<S>` that no process holds, when `--bg --resume <S>` runs with output piped, then stdout is `backgrounded · <S8> (idle — send a prompt to start)` followed by the four hint lines of 16, `<S8>` being the first 8 characters of `<S>`; the exit status is 0; the journal of `<S>` is unchanged; and the mock receives no request. Verify: an AS4 test, against `expected.idle` of `tests/fixtures/background/bg-resume.json`.
- [ ] AC8 Given `<S>` already running in the background, when `--bg --resume <S>` runs, then the Session `<S>` keeps running unchanged; a new Session `<copy>` starts with a new Session id and the forked history; stdout is `backgrounded · <copy> (idle — send a prompt to start)` and the four lines; stderr is ``note: session <S8> is already running in the background, so this started a copy as <copy>. `ryuzi attach <S8>` opens the original.`` and a line feed; and no journal file exists for the copy until it has a Turn. Verify: an AS4 test, against `expected.running`.
- [ ] AC9 Given the same, with a prompt `Follow-up while running.`, then stdout has `backgrounded · <copy>` without the idle text, stderr has the same note, the Provider request carries the copied history and the new prompt, and a new journal holds the copied history and the new Turn while `<S>`'s journal is unchanged. Verify: an AS4 test with the mock Provider, against `expected.runningWithPrompt`. By ADR 0025 only the history's facts and the prompt are compared, not any prose that Ryuzi's own system prompt adds.
- [ ] AC10 Given `--bg --resume <first 8 characters of S>`, then a copy starts, and stderr is ``note: started a copy of that conversation as <copy>. To continue a session under its own id, pass its full session id (lowercase, as `ryuzi agents --json` prints it) to --resume.`` and a line feed, whether the original runs or not. Verify: an AS4 test, against `expected.partialId`.
- [ ] AC11 Given `<S>` stopped by `stop`, when `--bg --resume <S> "Follow-up after stop."` runs, then stdout is `backgrounded · <S8>` and the four lines, stderr is empty, the same Session record is `working` again with its creation time unchanged, the Turn is appended to the journal of `<S>`, and `agents --json --all` lists `<S8>` with a new `pid` and `startedAt`. Verify: an AS4 test, against `expected.afterStop`.
- [ ] AC12 Given a conversation whose history was sent to another Provider than the Active Model's, when `--bg --resume <S> "prompt"` runs, then the Session waits at the history-transfer question, no request is sent, and an attached client that accepts it releases the prompt (root spec, "History dispatch rule" and "Detached work"). Verify: an AS4 test with two mock Providers.
- [ ] AC13 The ledger rows of R44 and R47 name their new proof and are `delivered`. Verify: `make docs-check` prints no failure for the family's `ledger.md`, and `make docs-index` leaves `index.md` unchanged afterwards.

## Test seam

AC1 to AC4 and AC6: an AS2 test on conhost (the family spec's Testing decisions name R44). The rest: an AS4 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change. Terminal cells are compared, not bytes: the reference's terminal-mode block (`modeResend`) names the modes of its own terminal layer, and Ryuzi sends the modes its own shell uses.

Guards, true today and kept: resuming a Session in the shell and `--fork-session` behave as before.

## Edge cases to pin

- A stopped Session woken by `attach` and detached at once is stopped or running as the recording shows, and has one process.
- `attach` by name is not covered by the fixture: it selects as `logs <name>` does (17) and is checked in this ticket's test.

## Scope

Owns: background-attach, and the state and proof of the ledger rows of R44 and R47.
Touches shared: the service's list of requests (adds attach, resize, wake).
Out of scope: respawn (19); the footer hint `← for agents` and its timing (the shell draws it once the agent view of 19 exists, ADR 0025 consequences); the other copy reasons of the reference (`open-elsewhere`, `handle-taken`, `unreadable`, `own-options`), which no recording covers.

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/attach-120x40.json`, `tests/fixtures/background/bg-resume.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.
- The names of the service's pipes and records are in the ADR of ticket 16.

## Open questions

None.
