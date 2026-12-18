---
id: f12-background-and-delegated-work/27
type: story
title: "Agent teams and teammate processes"
status: ready-for-agent
blocked_by: [09]
covers: [R62, R63]
areas: [agent-teams]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: Agent teams and teammate processes

## Outcome

R62, R63 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: set `RYUZI_EXPERIMENTAL_AGENT_TEAMS=1`, spawn a teammate in process with an Agent call that carries `name`, message it with SendMessage, and tear the team down.

## Why

The open work of R62, R63. Spec: f12-background-and-delegated-work R62, R63. The comparator's names `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS` and `CLAUDE_CODE_TEAM_TEARDOWN_PARK_TIMEOUT_MS` become `RYUZI_EXPERIMENTAL_AGENT_TEAMS` and `RYUZI_TEAM_TEARDOWN_PARK_TIMEOUT_MS` (ADR 0004). `TMUX_PANE` is a generic name and stays. In this build the session has one implicit team: the Agent tool's `team_name` is ignored (chunk-g998fret.js).

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R62, R63 name (existing).
- The hidden options `--agent-id`, `--agent-name`, `--team-name`, `--agent-color`, `--agent-type`, `--lead-verify-key` and `--teammate-mode`, which Ryuzi lists as hidden and does not act on (existing).
- `ledger rows R18, R19 of the family are delivered` (from 09)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R62, R63 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given `RYUZI_EXPERIMENTAL_AGENT_TEAMS=1` and `teammateMode` `in-process`, when an Agent call carries `name`, then the call starts a teammate that runs inside the Session's own process, ListAgents lists it with its state, and SendMessage reaches it, all as the new recording shows. Given the variable unset, then the same call starts what the recording shows instead. Given a teammate that calls Agent with `name`, then the result is `Teammates cannot spawn other teammates — the team roster is flat. To spawn a subagent instead, omit the `name` parameter.` Given a teammate that calls Agent with `run_in_background` true, then the result is `In-process teammates cannot spawn background agents. Use run_in_background=false for synchronous subagents.` The comparator's variable is `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS` (ADR 0004). Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference that this ticket adds under `tests/fixtures/background/`. The recording runs the reference in print mode or in an interactive terminal through the harness, whichever shows an in-process teammate. The refusals above are short functional texts and are compared word for word (ADR 0025). The comparator runs the lead and its teammates at the same time. Ryuzi runs one conversation at a time (ADR 0072), so the test compares each conversation's own requests and the tool results, and not the interleaving of the requests of two conversations.
- [ ] AC2 Given a running team, when the Session ends or the team is torn down, then the teammates stop, nothing of the team keeps running, and the files that the team left in the profile are those the recording shows. Given `RYUZI_TEAM_TEARDOWN_PARK_TIMEOUT_MS` set to a small value, then the wait for parked teammates ends within it, as the recording of the comparator's `CLAUDE_CODE_TEAM_TEARDOWN_PARK_TIMEOUT_MS` shows. Verify: an AS5 test (a controlled peer, then the Task lifecycle and cleanup) in a temporary profile and repository against the same new recording.
- [ ] AC3 Given `teammateMode` set to each of `auto`, `tmux`, `iterm2` and `in-process` in `.ryuzi/settings.json`, and `--teammate-mode` with each value, then the value is accepted and `--teammate-mode` wins over the setting as the recording shows. Given another value, then Ryuzi refuses it as the recorded parser does (the option's choices are `auto`, `tmux`, `iterm2` and `in-process`). Verify: an AS1 test (argv, pipes and a fresh profile, then bytes and exit status) against the same new recording.
- [ ] AC4 R63: given the process started with the hidden options `--agent-id`, `--agent-name`, `--team-name`, `--agent-color`, `--agent-type` and `--lead-verify-key`, then it acts as that teammate: its identity, its team and its agent type are those the options give, as the recording shows. `--plan-mode-required` is F08's (f08/R28). Verify: an AS1 test and an AS3 test against a new recording of the reference that this ticket adds. The recording starts the reference through the harness with these options in `argv`, where no team lead exists, and records what the process does when no lead answers.
- [ ] AC5 The ledger rows of R62 and R63 in `ledger.md` are `delivered` where the tests of AC1 to AC4 prove them, with `—` as their ticket. The harness runs on Windows with a minimal PATH and has no tmux and no iTerm2, so no recording shows a teammate spawned into a tmux or iTerm2 pane, nor the handshake with a spawning lead. R62 and R63 therefore read `partial`, each with a `gap:` that names the pane spawn or the lead handshake, and keep this ticket's number. `make docs-index` was run and the changed `index.md` is committed. Verify: read the two rows, then `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions, by the seam of each criterion: AS3 with the mock Provider for the requests and results, AS1 for the options, and AS5 in a temporary profile and repository for the teardown.

## Edge cases to pin

- A teammate that the Session's permission rules deny a tool to: the sub-agent rule of R16 applies (the parent's rules and mode judge its calls).

## Scope

Owns: agent-teams, and the state and proof of the ledger rows of R62, R63.
Touches shared: the Agent tool's handling of `name` (from 01), SendMessage and ListAgents (from 09), the hidden-option parser (the seven options acted on).
Out of scope: `--plan-mode-required` (f08/R28), the hook event `TeammateIdle` (F10), observer agents (28), and the one-at-a-time order of background sub-agents in ADR 0072, which this ticket does not change.

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The options are in chunk-ht86dyvc.js and the in-process teammate code in chunk-nkgzbsyw.js. The refusals above are in chunk-g998fret.js.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
