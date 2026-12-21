---
id: f12-background-and-delegated-work/11
type: story
title: "/subtask, /agents and /tasks in the shell"
status: ready-for-agent
blocked_by: [03, 07]
covers: [R25, R26, R32]
areas: [tui-agent-commands]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: /subtask, /agents and /tasks in the shell

## Outcome

`/subtask <task>` sends a sub-agent off with the conversation's context and the result comes back. `/agents` prints the notice that the command was removed and returns to the composer. `/bashes` opens what `/tasks` opens. Demo path: run `/subtask`, `/agents` and `/bashes` in the shell.

## Why

The open work of R25, R26 and R32. Spec: f12-background-and-delegated-work R25, R26, R32.

## Interfaces

Consumes (exists at this ticket's base):
- The `/tasks` command, its `Background` list and its detail views (existing; the tests of ledger row R32 name them).
- The composer's slash command list, where `/subtask` and `/agents` appear by name only (existing).
- `the built-in type registry and fork inheritance` (from 03)
- `ledger rows R4, R5, R7 of the family are delivered` (from 07)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R25, R26, R32 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given the shell and `/subtask <task>`, then the main conversation shows the sub-agent started with the full conversation context, the screen and the sub-agent's request equal the new recording, and the sub-agent's result comes back to the conversation as the recording shows. The recording shows which Agent type and which input the command uses, and Ryuzi uses the same. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 Given the shell and `/agents` with a project agent file present, then Enter prints the notice that the command was removed and the composer stays open, with no Provider request and no selection on Down, Enter or Escape. The notice is the rows of `agents-open` in `tests/fixtures/background/agents-command-with-project-agent-120x40.json` with the product name substituted (ADR 0003) and `.claude/agents/` and `~/.claude/agents/` replaced by Ryuzi's agent folders (ADR 0005). The notice ends before the last row of the recording, which links the reference's vendor documentation (ADR 0023: Ryuzi has no documentation address). Today `/agents` is only listed. Verify: an AS2 test on conhost (ADR 0001), which compares the screen, against the same fixture.
- [ ] AC3 Given a running background sub-agent, then `/bashes` opens what `/tasks` opens: the detail for one running item, or the `Background` list when several run. Verify: an AS2 test on conhost (ADR 0001), which compares the screen with the rows of `tests/fixtures/background/subagent-tasks-120x40.json` at `tasks-running` and `tasks-ended` for `/tasks`, against a new recording of the reference with `/bashes` that this ticket adds. The recording also shows whether `/bashes` is a hidden command in the command list, and Ryuzi follows it (ADR 0038). The alias belongs to F03's list of `other` items, and this ticket adds only its behaviour.
- [ ] AC4 The ledger rows of R25, R26 and R32 name their new proof and carry the state that the root spec's rules give. The row of R32 lists the test that runs `/bashes`. Keep a partial gap for any missing F02 action or F03 alias listing. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079).

The family spec's Testing decisions: an AS2 test on conhost (ADR 0001), which compares the screen.

Guard, true before this ticket: `/tasks` opens the `Background` list and the detail views as `subagent-tasks-120x40.json` records (the tests `background_footer.rs::open_list` and `subagent_recordings.rs::subagent_tasks_run_1` name them). These tests must keep passing.

## Edge cases to pin

- `/subtask` without a task text gets the answer that the recording shows.

## Scope

Owns: tui-agent-commands, and the state and proof of the ledger rows of R25, R26 and R32.
Touches shared: the composer's command table in the shell, after 03 and 07.
Out of scope: the footer and the shell list, which exist; the other aliases of F03's list.

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/agents-command-with-project-agent-120x40.json`, `tests/fixtures/background/subagent-tasks-120x40.json`; the rows of the notice are named in the `agents-open` note, in `fixtures/discovery/argument-rows-and-hidden-commands-120x40.json`.
- The reference's commands: `chunk-apeq4vjx.js` (`subtask`, the notice text).
- The composer's command table is `("tasks", "")` to `Effect::Tasks` in `apps/cli/src/adapters/input/tui/composer/enter_run_menu.rs`; no `bashes` alias exists there yet.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
