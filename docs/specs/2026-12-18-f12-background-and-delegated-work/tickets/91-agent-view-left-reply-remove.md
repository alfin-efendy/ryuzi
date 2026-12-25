---
id: f12-background-and-delegated-work/91
type: story
title: "Leave for the agent view with ←, and reply or remove there"
status: ready-for-agent
blocked_by: [18, 20, 23, 90]
covers: [R42, R44, R46]
areas: [agent-view-session-actions]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 91: Leave for the agent view with ←, and reply or remove there

## Outcome

← in an empty composer goes to the agent view, and in the view Space replies to a Session and Ctrl+X removes it. Demo path: in the shell press ←, see your Session among the others, press Space, answer it, and press Enter to return.

## Why

The shell's footer says `← for agents`, and the key does nothing. The recorded footer of the view offers a reply and a removal, which Ryuzi lacks. Spec: f12-background-and-delegated-work R42, R44 and R46.

## Interfaces

Consumes (exists at this ticket's base):
- `the agent view opens the selected Session and takes its Client back` (from 90).
- The detach of a Client (from 18), the hand-over of a shell (from 20) and `rm` with its safe removal (from 23).
Produces (exact, because later tickets and the ledger build on it):
- `the Left key leaves a Session for the agent view`

## Acceptance criteria

- [ ] AC1 What the present recordings leave out is recorded: ← in the shell before any prompt, with a draft, while a Turn runs, and in an attached Session; Space on a waiting, a working and a stopped Session; Ctrl+X on each and on one whose worktree has changes, with every question. Verify: a new recording `agent-view-actions-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 ← in the shell with an empty composer opens the view with the Session in it, as step `bg-panel` of `subagent-background-120x40.json` records it, and Enter returns to it. With a draft the key moves the cursor. Verify: an AS2 test in `apps/cli/tests/terminal_agents.rs`, and a unit test for the draft.
- [ ] AC3 ← in an attached Session gives the terminal to the view while the Session runs on. Verify: a test in `apps/cli/tests/background/attach.rs`.
- [ ] AC4 Space takes a reply and sends it to the selected Session as recorded, once. Verify: a test that finds one prompt in that Session's next request.
- [ ] AC5 Ctrl+X removes a Session as `rm` does: work that would be lost is kept and named. Verify: a test in `apps/cli/tests/background/remove.rs` with a changed worktree.
- [ ] AC6 With the agent view switched off, the footer does not offer the key and the key does nothing. Verify: a test in `apps/cli/tests/background/disabled.rs`.
- [ ] AC7 The ledger rows of R42, R44 and R46 name the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

Conhost tests with a service of the test's own profile (ADR 0001), and the view's unit seam.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: agent-view-session-actions.
Touches shared: the shell's footer and keys, the hand-over and the removal of a job.
Out of scope: Ctrl+B d and a changed key for these actions (F02); rename, pin, group, find and the shortcuts panel (F02); what the hand-over carries (87).

## Hints (may be stale)

- The functions to change most are the key handling of the shell in `conversation/background.rs`, where `Key::Left` is taken and ignored, and `run` in `apps/cli/src/adapters/input/tui/agent_view.rs`.
- `agent_view::from_session` already opens the view from a Session that `/background` leaves.

## Open questions

None.
