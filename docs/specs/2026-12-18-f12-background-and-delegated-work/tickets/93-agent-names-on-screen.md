---
id: f12-background-and-delegated-work/93
type: story
title: "Show the names of agents and monitors as recorded"
status: ready-for-agent
blocked_by: [05, 09, 12]
covers: [R15, R18, R30]
areas: [agent-names-on-screen]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 93: Show the names of agents and monitors as recorded

## Outcome

The shell names the agent it runs as, a named sub-agent and a Monitor. Demo path: start `ryuzi --agent reviewer` with a definition of that name, and see `@reviewer` in the header and the name on the composer's border.

## Why

A shell started as an agent does not say so, a named sub-agent's row lacks its name, a Monitor is counted as a shell, and a definition whose Model is a family name sends that name as it stands. Spec: f12-background-and-delegated-work R15, R18 and R30.

## Interfaces

Consumes (exists at this ticket's base):
- The main conversation as an agent (from 05), named sub-agents (from 09) and the Monitor tool (from 12).
Produces (exact, because later tickets and the ledger build on it):
- `the shell shows the names of its agent, sub-agents and monitors`

## Acceptance criteria

- [ ] AC1 With `--agent reviewer` the third header row starts with `@reviewer` and the composer's top border ends with the name, as `agent-options-120x40.json` records them. Verify: a unit test that compares the screen `start`.
- [ ] AC2 The panel row of a named sub-agent shows its name before its description, as `list-agents-command-120x40.json` records `alpha`. Verify: a unit test in `apps/cli/src/adapters/input/tui/tests/subagent_recordings.rs`.
- [ ] AC3 A running Monitor counts as `1 monitor` in the footer, as `bg-monitor-tty-120x40.json` records it, beside the shells. Verify: a unit test in `apps/cli/src/adapters/input/tui/tests/background_footer.rs`.
- [ ] AC4 A definition with the Model `haiku` that runs as the main conversation sends the Provider's Model of that family, as case `main-model` of `agent-options-print.json` records it. Verify: a test in `apps/cli/tests/tool_loop/agent_options.rs` that replays the case.
- [ ] AC5 The ledger rows of R15, R18 and R30 name the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The shell's unit seam, and the print Client against the offline Provider.

The recording exists; do not record again. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: agent-names-on-screen.
Touches shared: the header, the footer and the Model choice.
Out of scope: an agent's colour, which no recording shows; `persistent` monitors, whose count follows the same rule; the family variables (F04).

## Hints (may be stale)

- The function to change most is `footer_counts` in `apps/cli/src/adapters/input/tui/conversation/submit.rs` and the rows built from it in `conversation/background.rs`.
- A family name of a sub-agent's Model is already resolved in `crates/ryuzi-engine/src/application/tools/agent.rs`; the main conversation takes the same way.

## Open questions

None.
