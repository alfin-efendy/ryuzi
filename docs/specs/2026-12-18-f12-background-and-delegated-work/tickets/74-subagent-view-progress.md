---
id: f12-background-and-delegated-work/74
type: story
title: "Show a running sub-agent's spinner and progress summary in the shell"
status: ready-for-agent
blocked_by: [06, 72]
covers: [R8, R22]
areas: [tui-agent-views, agent-progress]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 74: Show a running sub-agent's spinner and progress summary in the shell

## Outcome

Demo path: start a background sub-agent whose shell command runs for a minute, open its view with Down twice and Enter, and see a spinner row with a verb, its time and tokens and a tip under its activity. After about 30 s, the agent's footer row shows the summary of its progress in place of its description.

## Why

Ticket 72 drew a sub-agent's replies and tool calls in its view, and its recording `subagent-view-activity-120x40.json` holds two things the shell still lacks. While the sub-agent works, its view has a spinner row with a tip, as the main conversation has during a Turn. After its first 30 s, the agent's footer row replaces the description with a progress summary that a one-Turn fork of the sub-agent writes. Print mode builds that fork behind `RYUZI_AGENT_PROGRESS_SUMMARIES` (ticket 06); the shell runs none. Spec: f12-background-and-delegated-work R8 and R22.

## Interfaces

Consumes (exists at this ticket's base):
- The view of a sub-agent with its replies and calls, and its proof (from 72).
- The progress summary fork, its switches and its 30 s check, in print mode (from 06).
- The main conversation's spinner row with its verbs and tips.
Produces (exact, because later tickets and the ledger build on it):
- `ledger row R8 names the view's spinner row and the footer row's summary in its proof`
- `ledger row R22 names the shell's summaries in its proof`

## Acceptance criteria

- [ ] AC1 Before it settles the shell's rule, the ticket reads the comparator's source for when the interactive shell runs a background sub-agent's progress summaries: the gates of both `enableSummarization` sites in chunk-g998fret.js and the switches. Verify: the report names each gate and the line it read. Where the source and the recording disagree, the recording wins, and the report says so.
- [ ] AC2 In the shell, a running background sub-agent gets the progress summary fork on the rule AC1 found, with the same request, Model, tools and stop as print mode's. When a summary arrives, the agent's footer row shows it in place of the description, as the recording shows `ok` from the mock. `RYUZI_DISABLE_AGENT_PROGRESS_SUMMARIES` keeps the description. Verify: a unit test in `apps/cli/src/adapters/input/tui/tests/subagent_recordings.rs` on a controlled clock finds the fork's request at the mock and the summary on the footer row, and a second test with the disable switch finds neither.
- [ ] AC3 While the sub-agent runs, its view draws a spinner row with a verb, the agent's time and tokens, and a tip under it, as the main conversation draws its own; the row leaves when the sub-agent ends. Verbs, times, token counts and tips are observations only. The tips are Ryuzi's own, worded as the main spinner words them (ADR 0079). Verify: the conhost test `terminal_subagent_failure::a_sub_agents_view_draws_its_replies_and_calls` compares the spinner and tip rows of the screens `enter`, `running-later`, `returned` and `ended` with the verb, the counts and the tip masked.
- [ ] AC4 The ledger rows of R8 and R22 name the new proof. R8 is delivered unless a recorded part stays unbuilt. The detailed transcript's longer footer stays in R8's gap as the main transcript's footer (F02). Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The shell's unit seam of `subagent_recordings.rs` (`background_shell`, `hold_prompt`, the offline Provider) with a controlled clock, and an AS2 test on conhost (ADR 0001), which compares the screen.

The recording exists; do not record again. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: tui-agent-views (the view's spinner row and the agent's footer row); agent-progress (the shell's use of the summary fork).
Touches shared: the shell's background agents code, `conversation/spinner.rs`.
Out of scope: the detailed transcript's longer footer (`↑/↓ to scroll · v to open in notepad`), which is the main transcript's own (F02); summaries of a foreground Agent call and of a workflow's agents; the teammate view (R62).

## Hints (may be stale)

- The view is drawn by `apps/cli/src/adapters/input/tui/conversation/subagent_view.rs`; the main spinner and its tips are `conversation/spinner.rs`.
- `crates/ryuzi-engine/src/application/tools/agent/progress.rs` holds the switches (`RYUZI_AGENT_PROGRESS_SUMMARIES`, `RYUZI_DISABLE_AGENT_PROGRESS_SUMMARIES`) and the fork; `apps/cli/src/main.rs` reads them for print mode near the line that names both.
- In print mode the summary reaches stream-json as `task_progress`. In the shell, the engine's launcher for background sub-agents (ticket 38) hands each record to the shell, which keeps a running agent's row (`conversation/agents.rs`).
- The recording's footer row is `❯ ● general-purpose  Say SUB_VIEW … 8s · ↓ 17 tokens`. From step `returned` on, the description is replaced by `ok`.
- R22's gap says the interactive fork gates and the shell's views are unmeasured and unbuilt. Name what this ticket builds there.

## Open questions

None.
