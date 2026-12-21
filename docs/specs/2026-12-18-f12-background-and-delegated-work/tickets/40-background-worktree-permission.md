---
id: f12-background-and-delegated-work/40
type: story
title: "A background worktree waits for an attached Client"
status: ready-for-agent
blocked_by: [16, 17, 18, 22]
covers: [R56]
areas: [background-worktree-permission]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: A background worktree waits for an attached Client

## Outcome

An unattended Action stays pending. Demo path: launch with `--bg -w`, inspect the waiting Session and attach to approve the command.

## Why

Only the attached Client can answer the permission prompt. Spec: f12-background-and-delegated-work R56.

## Interfaces

Consumes (exists at this ticket's base):
- `ledger rows R39, R40 of the family are delivered` (from 16)
- `ledger rows R41, R43, R45 of the family are delivered` (from 17)
- `ledger rows R44, R47 of the family are delivered` (from 18)
- `Session worktree creation applies the branch, folder, lock and settings of 22` (from 22)
Produces (exact, because later tickets and the ledger build on it):
- `background Sessions pass -w through to Session startup and wait for attached approval`

## Acceptance criteria

- [ ] AC1 Given a git repository and a running service, when `--bg -w c12wt --permission-mode default "Create the marker directory."` runs and the Model calls Bash with `mkdir marker`, then `agents --json` lists the Session with `cwd` the worktree, `status` `waiting`, `waitingFor` `permission prompt` and `state` `blocked`, and no `marker` exists. When a client started with `attach <id>` answers `Yes`, then `marker` exists inside the worktree and not in the main checkout. The dialog has no choice that switches to auto mode (ADR 0025), and the header rows of the screen name Ryuzi where the recording names the comparator (ADR 0003). Verify: an AS5 test (a second client attaches to the Session) in a temporary profile and repository, against the `expected.launch`, `expected.waitingOnPermission`, `expected.attach` and `expected.afterApproval` entries of `tests/fixtures/background/bg-worktree-permission.json`, comparing the screen rows except those the two ADRs change.
- [ ] AC2 Close R56 with 40 and retain 22's proof when the background test passes and all earlier gaps are covered. Otherwise keep the remaining gaps explicit. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Replay the existing fixture at AS5. Compare the isolated branch and cwd, absence of effects before approval and exactly one effect afterwards. No new measurement.

## Scope

Owns: background-worktree-permission.
Touches shared: service launch options and worktree startup.
Out of scope: removal and default isolation (23).

## Open questions

None.
