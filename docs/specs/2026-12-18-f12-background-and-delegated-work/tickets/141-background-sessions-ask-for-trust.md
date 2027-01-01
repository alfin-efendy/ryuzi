---
id: f12-background-and-delegated-work/141
type: story
title: "A background Session asks for the trust of its folder"
status: ready-for-agent
blocked_by: []
covers: [R39]
areas: [launch/trust]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 141: A background Session asks for the trust of its folder

## Outcome

A background Session in a folder that nobody trusted asks for the trust before it reads or runs anything of the folder, where the reference asks. Demo path: take the trust of a folder away, attach to its background Session and read the question.

## Why

2.1.341: "Changed demo mode (`IS_DEMO`) and background sessions to ask for folder trust; to skip it, set `projects["<path>"].hasTrustDialogAccepted` to `true` in `~/.claude.json`". Ryuzi refuses such a launch with `Workspace not trusted. Run` and the command, as `tests/fixtures/background/bg-launch-piped.json` recorded on 2.1.337, and it refuses to wake a Session whose folder lost its trust. So nothing of the folder runs unasked. What a person sees in 2.1.358 is not recorded. Spec: f12-background-and-delegated-work R39.

## Interfaces

Consumes (exists at this ticket's base):
- The refusal of an untrusted Workspace at `--bg`, in the agent view and in the service, and the trust dialog of the shell (existing, ADR 0023, ADR 0089).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when `--bg "<prompt>"` starts in a folder that is not trusted, on a pipe and on a terminal, when the agent view starts a Session there, when a Session is attached, woken and restarted after the trust of its folder was taken out of the state file, and when the person answers the question with Yes and with No, then stdout, stderr, the status, the screens, the job and the requests are recorded. Verify: the new fixture tests/fixtures/background/background-trust-358-120x40.json exists and names 2.1.358.
- [ ] AC2 Given each launch, then Ryuzi refuses or asks as recorded, in the recorded words with its own name. Verify: a test per case compares the fixture.
- [ ] AC3 Given a Session that waits for this answer, then `agents` and the view show it as waiting, no request goes to a Provider, and no settings file, instruction file, hook or tool server of the folder is read or started. Verify: a test with a project hook that writes a file finds none, and the mock Provider's log is empty.
- [ ] AC4 Given Yes, then the trust is saved as the shell's dialog saves it, and the Session goes on with its prompt once. Given No, then it ends, and the job says why as recorded. Verify: a test per answer.
- [ ] AC5 Given `hasTrustDialogAccepted` `true` for the folder in Ryuzi's state file, then nothing is asked. Verify: a test.
- [ ] AC6 The ledger row of R39 names the new fixtures and tests as proof, and what this ticket builds or measures leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS4 and AS5 of the root spec: background Sessions in a temporary profile, seen through the executable, the jobs and the processes. The question is compared at AS2.

## Edge cases to pin

- The home folder, whose trust lasts for one Session only: the background Session asks or goes without the folder's settings, as recorded.
- When the recording shows that 2.1.358 refuses each of these launches as 2.1.337 did, and only an attached Session asks, then AC2 keeps the refusals, and AC3 to AC5 hold for the attached one.

## Scope

Owns: launch/trust.
Touches shared: the trust dialog (F09) and the service's check of a Workspace.
Out of scope: demo mode, which is an internal variable of the vendor (F14), linked worktrees of a trusted repository (127), the dialog's look (f09-settings-and-policy/34), and added folders.

## Open questions

None.
