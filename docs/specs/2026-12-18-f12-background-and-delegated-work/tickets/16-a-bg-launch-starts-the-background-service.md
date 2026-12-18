---
id: f12-background-and-delegated-work/16
type: story
title: "A --bg launch starts the background service"
status: ready-for-agent
blocked_by: []
covers: [R39, R40]
areas: [background-service]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: A --bg launch starts the background service

## Outcome

R39 and R40 of the family spec hold in Ryuzi, as the ledger rows describe the gap today, except the two parts named in Scope. Demo path: in a temporary profile and a trusted repository, run `ryuzi --bg "Say hello."` with output piped. Stdout shows `backgrounded · <8 characters>` and four hint lines, stderr shows `Starting background service…`, the exit status is 0, and the Session keeps running at its prompt after its Turn.

## Why

The open work of R39 and R40. Spec: f12-background-and-delegated-work R39, R40. The row of R39 is `in; Deviates: ADR 0025`, because the reference's background Session starts in auto mode and Ryuzi has no auto mode.

Variable names. The reference reads `CLAUDE_CODE_DAEMON_COLD_START`. Ryuzi reads `RYUZI_DAEMON_COLD_START` and never `CLAUDE_*` (ADR 0004). A recording sets the reference's name, and Ryuzi's test sets the Ryuzi name.

## Interfaces

Consumes (exists at this ticket's base):
- The command-line parser, which knows `--bg` as a word only (existing).
- The interactive shell, which a background Session runs in a pseudo terminal (existing).
- Session journals and `--resume` of a Session (existing, F06's).
Produces (exact, because 17, 18, 20, 21, 23 and 24 build on it):
- `A background Session is a Session whose process the background service starts, owns and restarts`
- `A launch request from a client to the service`
- `A record in the profile per background Session`
- `The first background launch in a profile starts the service as a process that outlives the client`
- `The ADR of ticket 16, which names the service's lock, log, pipes and records`
- `ledger rows R39, R40 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given a trusted repository, a temporary profile with no service running, and stdout and stderr piped, when `--bg "Say hello."` runs, then stdout is exactly `backgrounded · <short>`, a line feed, and these four lines, with `<short>` the first 8 characters of the new Session id; stderr is `Starting background service…` and a line feed; the exit status is 0; and the mock Provider has received no request when the client exits. The four lines are two spaces, the command padded with spaces to 26 characters, then the text: `ryuzi agents` with `list sessions`, `ryuzi attach <short>` with `open in this terminal`, `ryuzi logs <short>` with `show recent output`, and `ryuzi stop <short>` with `stop this session`. Verify: an AS4 test in a temporary profile and repository, against `tests/fixtures/background/bg-launch-piped.json` (`expected.launches[0]`), with `claude` replaced by `ryuzi` (ADR 0003) and the padding kept (source: `chunk-06334fgv.js`, `padEnd(26)`).
- [ ] AC2 Given the service already runs, when `--bg "Say hello."` runs again, then stdout has the same block with a new `<short>`, stderr is empty, and no second service process exists. Verify: an AS4 test, against `expected.launches[1]` of the same fixture.
- [ ] AC3 Given a background Session, when its Turn ends, then the Session process is still alive at an empty prompt, and the client that launched it has long exited. Verify: an AS4 test that holds the mock's reply until the client has exited, then releases it, and reads the Session record and the journal.
- [ ] AC4 Given `--bg -p "Say hello."` (and `-p --bg "Say hello."`), then the exit status is 1, stdout is empty, and stderr is ``--bg and --print conflict: --print never starts the interactive session that `ryuzi agents` attaches to, so the job would be unattachable. The prompt is the positional — drop --print: `ryuzi --bg '<task>'`.`` and a line feed. Verify: an AS4 test, against `negativePaths[0]` of the fixture.
- [ ] AC5 Given a Workspace with no trust entry, when `--bg "Say hello."` runs, then the exit status is 1, stdout is empty, stderr is ``Workspace not trusted. Run `ryuzi` in <workspace> once and accept the trust prompt, then retry.``, and no service is started and no Session record is written. Verify: an AS4 test, against `negativePaths[2]`.
- [ ] AC6 Given `--bg` without a prompt, then the exit status is 0 and stdout is `backgrounded · <short> (idle — send a prompt to start)` followed by the four lines of AC1; the Session records no Turn and the mock receives no request. Verify: an AS4 test, against `negativePaths[4]`.
- [ ] AC7 Given `--bg --session-id <uuid> "Say hello."`, then the Session gets a new id of its own, and stderr is `warning: --bg manages the session id; ignoring --session-id (use --resume <id> to continue an existing session)` and a line feed, then `Starting background service…`. Verify: an AS4 test, against `negativePaths[3]`.
- [ ] AC8 Given `--bg "<prompt>"` with no `--permission-mode`, and a Model reply that calls Bash with `mkdir marker`, then the Session runs in `default` mode: the call does not run, no `marker` folder appears, and the Session stays alive. Verify: an AS4 test with the mock Provider (ADR 0025: interactive mode starts in `default`; spec D6).
- [ ] AC9 Given a background Session whose process is killed from outside, then the service starts the Session again from its journal, `--resume`-style, with the same Session id, about 10 seconds after the death (the reference's recorded 10.0 to 10.5 seconds), and the restart makes no Provider request. Verify: an AS4 test that reads the Session record before and after, against `expected.afterRestart` of `tests/fixtures/background/agents-list-piped.json`.
- [ ] AC10 Given a service that cannot be started or does not answer the launch request, then stdout holds no `backgrounded`, the exit status is not 0, and stderr says that the background service did not start or did not answer. Verify: an AS4 test with a launcher that fails, and one with a service that never answers (spec, "Behaviour, edge cases and errors"; the reference's wording is `The background service isn't running.`, `chunk-06334fgv.js`).
- [ ] AC11 Given `RYUZI_DAEMON_COLD_START=transient` or unset, then the first launch starts a transient service for the login session, as AC1 shows. Verify: an AS4 test of the setting reader for `RYUZI_DAEMON_COLD_START` and the `daemonColdStart` setting, with `transient` as the default (source: `chunk-5kmbjrwz.js`, `Psi`).
- [ ] AC12 A new ADR exists under `docs/adr/` and records the places and names that the Produces lines above call for. Verify: `make docs-check` prints no failure for `docs/adr/`, and a reviewer finds the file in the diff.
- [ ] AC13 The ledger row of R39 names its new proof and is `delivered`. The row of R40 names its new proof and is `partial`, with a gap that names the `ask` value of `daemonColdStart` and the exit of the idle service (17 delivers the second). Verify: `make docs-check` prints no failure for the family's `ledger.md`, and `make docs-index` leaves `index.md` unchanged afterwards.

## Test seam

The family spec's Testing decisions: an AS4 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change. One writer per Session (spec Constraints): the client never appends to the Session journal after the service owns it. The test sets `RYUZI_CONFIG_DIR` to a temporary folder, so nothing outside it changes, and it ends every process it started by the id it recorded.

By ADR 0025 the prose the Provider receives is not compared here. The title, state classification and label requests are 21's.

## Edge cases to pin

- A launch while another launch is starting the service: one service, two Sessions.
- A prompt in the working directory's name with spaces or quotes reaches the Session unchanged.

## Scope

Owns: background-service, and the state and proof of the ledger rows of R39 and R40.
Touches shared: the command-line parser's `--bg` entry (one place); the Session record in the profile.
Out of scope: `agents`, `logs`, `stop`, `attach` and the other commands (17 to 21). The `ask` value of `daemonColdStart` (it offers to install the service persistently, which no recording can show; see the owner's question reported with this review). The exit of the idle service, which needs `stop` (17).

## Hints (may be stale)

- A background Session's short id is the first 8 characters of its Session id. A launch request carries the working directory, the prompt (optional) and the options of the launch, and is answered when the service owns the Session; a launch that is not answered is not reported as backgrounded. The record holds the short id, the Session id, the working directory, the creation time, the name and a state that tells a running, an idle, a crashed and a stopped Session apart. The ADR also records how Ryuzi names the service's processes. A later service run reuses the running service.

- Fixtures of these rows: `tests/fixtures/background/bg-launch-piped.json`, and for AC9 `tests/fixtures/background/agents-list-piped.json`. `tests/fixtures/background/bg-start-1-print.json` records a Bash command in the background and is not a `--bg` recording.
- The reference's process shape (transient service, pseudo terminal host, headless console) is in `expected.processes` of the fixture. Ryuzi's names are its own, recorded in the ADR of AC12.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
