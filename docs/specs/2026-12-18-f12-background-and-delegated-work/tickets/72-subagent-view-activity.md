---
id: f12-background-and-delegated-work/72
type: story
title: "Show a sub-agent's replies and tool calls in its view"
status: ready-for-agent
blocked_by: [08]
covers: [R8]
areas: [tui-agent-views]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 72: Show a sub-agent's replies and tool calls in its view

## Outcome

Demo path: start a background sub-agent that runs a Bash command, press Down twice and Enter while it runs, and watch its replies and tool calls appear in its view between its prompt and its end.

## Why

The owner's smoke test of 2026-12-23 opened a sub-agent's view and saw only the prompt the main conversation gave it and its result, with none of its tool calls. Ryuzi's view draws the prompt and the end alone (ticket 08). The engine already hands every reply and tool result of the sub-agent to the shell, which writes them to the agent's journal and does not draw them. Spec: f12-background-and-delegated-work R8.

## Interfaces

Consumes (exists at this ticket's base):
- The view of an agent opened by Down and Enter, and its proof (from 08).
- The agent's journal that the shell writes from what the turn loop records (`AgentJournal` in the shell's background code).
Produces (exact, because later tickets and the ledger build on it):
- `ledger row R8 of the family is delivered`

## Acceptance criteria

- [ ] AC1 The reference's view of a sub-agent with tool calls is recorded: a background sub-agent that makes one Bash call and then ends, with the view opened while the call runs and after it returned, after the end, and Ctrl+O pressed inside the view. Verify: a new recording `subagent-view-activity-120x40.json` in `tests/fixtures/background/`, made through the measurement harness for 2.1.337, with the same masking as `subagent-bash-120x40.json`.
- [ ] AC2 Ryuzi's view of an agent draws its replies and tool calls as the recording shows them, as they arrive, with a call still running drawn as running, and its end once; Ctrl+O inside the view does what the recording shows. A Session without a transcript path shows the same view. Verify: an AS2 test on conhost (ADR 0001) that compares the screens of AC1's recording, and a unit test in `apps/cli/src/adapters/input/tui/tests/subagent_recordings.rs` that runs a Bash call in a held background agent and finds its call row and its output row between the prompt and the end.
- [ ] AC3 The agent's journal still holds every record it held before. Verify: the unit test of AC2 with a Session journal finds the Bash call and its output in `subagents/agent-<id>.jsonl`.
- [ ] AC4 The ledger row of R8 names its new proof and is delivered. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

An AS2 test on conhost (ADR 0001), which compares the screen; and the shell's unit seam of `subagent_recordings.rs` (`background_shell`, `hold_prompt`, the offline Provider).

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: tui-agent-views, and the state and proof of the ledger row of R8.
Touches shared: the shell's background agents code.
Out of scope: the tool rows of a teammate's view (R62), and the live rows of a foreground Agent call.

## Hints (may be stale)

- The view is drawn in `apps/cli/src/adapters/input/tui/shell.rs` (the branch that draws `› From main`, `❯ <prompt>` and the child's end).
- What the turn loop records reaches the shell's `Transcript` through the launcher; the shell's `AgentJournal::record` writes it and keeps a copy no view reads. `agent_keeper` attaches no journal when the Session has no transcript path, so the view needs its own copy of the messages, kept per agent ID and dropped when the agent's row is cleared.
- `conversation::preview` lays out a Session's records as the main transcript does, and may lay out the agent's.
- Fixtures near this one: `tests/fixtures/background/subagent-navigation-120x40.json` (the view), `subagent-bash-120x40.json` (a sub-agent's Bash call and its journal records), `subagent-detailed-transcript-120x40.json` (Ctrl+O on a call).

## Open questions

None.
