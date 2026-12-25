---
id: f12-background-and-delegated-work/75
type: bug
title: "Wake a background Session where it stood"
status: ready-for-agent
blocked_by: [18, 19, 40, 64]
covers: [R40, R42, R44, R48, R56]
areas: [background-wake]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 75: Wake a background Session where it stood

## Outcome

A stopped background Session that is woken or restarted goes on with the conversation, the folder and the permission mode it had when it stopped. A Session whose conversation another live process has open is not woken. Demo path: open a background Session with `attach`, use `/clear`, press Shift+Tab, stop it, attach again, and see the new conversation in the mode you chose.

## Why

A wake starts the Session from what its launch said, not from what the Session became. The reference keeps the job up to date and checks first who holds the conversation. Spec: f12-background-and-delegated-work R40, R42, R44, R48 and R56.

## Current behaviour

Four faults, read in the code and not run:

- `attach` to a stopped Session starts a worker even when another live process has the conversation open. Only `respawn` checks that.
- After `/clear` or `/resume` in the Session, a wake or a restart goes back to the conversation of the launch, because the job never names the new one.
- A wake starts in the Workspace of the launch, also when the job names a worktree. A restart starts in the worktree.
- A mode changed with Shift+Tab is not written to the job, so the next wake takes the mode of the launch.

To reproduce the second one: start a prompt with `--bg`, attach, use `/clear`, send a prompt, detach, `stop` it, and attach again.

## Interfaces

Consumes (exists at this ticket's base):
- The wake of a stopped Session by `attach` (from 18).
- The restart, and its check whether the conversation is open elsewhere (from 19).
- The job's worktree, and the options a job keeps (exist already).
Produces (exact, because later tickets and the ledger build on it):
- `a wake and a restart start from the same conversation, folder and mode`

## Acceptance criteria

- [ ] AC1 The reference's wake is recorded for a Session that used `/clear`, one whose mode was changed, one that entered a worktree, and one whose conversation a second Client has open. Each is stopped and attached again. A case the harness cannot run is named in the fixture's `coverage` with the source line that stands for it. Verify: a new recording `background-wake-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 When another live process has the conversation open, `attach` to a stopped Session starts no worker, leaves the job as it was and says why in one line, as `respawn` does. Verify: a test in `apps/cli/tests/background/attach.rs`, modelled on `respawn_refuses_a_conversation_another_process_has_open`.
- [ ] AC3 After `/clear` or `/resume` in a background Session, a wake, a `respawn` and a restart after a crash resume the conversation the Session was in. A job whose conversation id the Session did not write itself is still refused. Verify: tests in `apps/cli/tests/background/attach.rs` and `restart.rs`; `wake_refuses_a_different_session_with_the_same_short_id` still holds.
- [ ] AC4 A Session that made a worktree is woken in it while the folder exists. Verify: a test in `apps/cli/tests/background/worktree.rs`.
- [ ] AC5 A mode the person changes in the Session is kept in the job, as `agent-view-options-120x40.json` records it in the forwarded options of its first launch, and the next wake starts in it. Verify: a test in `apps/cli/tests/background/attach.rs`.
- [ ] AC6 ADR 0089 gets a dated note that says which conversation a job names and who may change it. Verify: the note is in the ADR.
- [ ] AC7 The ledger rows of R40, R42, R44, R48 and R56 name the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The published CLI against a service of its own profile, as `apps/cli/tests/background/` runs it on conhost (ADR 0001).

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: background-wake (the wake request, the saved launch and what the Session writes to its job).
Touches shared: the service's restart code and the shell's job writer.
Out of scope: asking again for a Turn that a crash interrupted (f06-sessions-and-history); the restart rules themselves (64); platforms other than Windows.

## Hints (may be stale)

- The function to change most is `Service::wake` in `crates/ryuzi-engine/src/adapters/output/daemon/windows.rs`. Next to it are `saved_launch`, `started_again` and `open_elsewhere`; `started_again` already picks the worktree.
- The shell writes its job through `conversation/job.rs` and `daemon::update_job`.
- Source: chunk-vgmev1xj.js and chunk-jf5bp8cv.js refuse with `resume_session_live_elsewhere`; chunk-tg43g3rb.js writes `resumeSessionId`; chunk-dmyq58fg.js restarts from it.

## Open questions

None.
