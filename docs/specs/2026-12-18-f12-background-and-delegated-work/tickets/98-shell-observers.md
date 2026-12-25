---
id: f12-background-and-delegated-work/98
type: story
title: "Run observer agents in the shell"
status: ready-for-agent
blocked_by: [28, 79]
covers: [R64]
areas: [agent-observers-shell]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 98: Run observer agents in the shell

## Outcome

With observer agents switched on, an agent type's observers watch its conversation in the shell as in print mode. Demo path: start the shell with `RYUZI_EXPERIMENTAL_OBSERVER_AGENTS` and `--agent` naming a type with an observer, send a prompt, and see the observer's report arrive.

## Why

The switch does nothing in the shell. A person who sets it there gets no observer and no word about it. Spec: f12-background-and-delegated-work R64.

## Interfaces

Consumes (exists at this ticket's base):
- Observers in print mode (from 28).
- `both background switches apply to sub-agents in both Clients` (from 79).
Produces (exact, because later tickets and the ledger build on it):
- `the shell runs the observers of an agent type`

## Acceptance criteria

- [ ] AC1 The interactive reference is recorded: an observer of the main agent and one of a sub-agent's type, its row in the panel and in the footer, a report during a Turn and while the shell is idle, Escape, and an exit while an observer works. Verify: a new recording `observer-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 The shell starts the observers on the rules of print mode and sends each digest once. Verify: a unit test in `apps/cli/src/adapters/input/tui/tests/subagent_recordings.rs` that reads the requests at the offline Provider.
- [ ] AC3 A report reaches the observed conversation and is drawn as recorded. Verify: a unit test that compares the rows.
- [ ] AC4 Without the switch the shell's requests and rows are unchanged, and at an exit no observer is left. Verify: a unit test for each.
- [ ] AC5 The ledger row of R64 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The shell's unit seam against the offline Provider.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: agent-observers-shell.
Touches shared: the Agent launch code and the shell's background agents code.
Out of scope: observers of plugin agents and their hooks (F10); stopping one observer with TaskStop; observers after a resume.

## Hints (may be stale)

- The function to change most is `enable_agents_with` in `crates/ryuzi-engine/src/application/tools/agent.rs`, where `observers_on` excludes the shell. The observers are in `application/tools/agent/observers.rs`.

## Open questions

None.
