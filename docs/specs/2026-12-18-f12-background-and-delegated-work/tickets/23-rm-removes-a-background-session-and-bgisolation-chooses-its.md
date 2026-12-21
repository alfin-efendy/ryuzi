---
id: f12-background-and-delegated-work/23
type: story
title: "rm removes a background Session and bgIsolation chooses its folder"
status: ready-for-agent
blocked_by: [16, 17, 22, 25, 40]
covers: [R46, R54]
areas: [background-rm]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: rm removes a background Session and bgIsolation chooses its folder

## Outcome

R46, R54 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: start a Session with `--bg -w` and run `rm` with and without uncommitted changes in its worktree. Then start a Session in a repository with `worktree.bgIsolation` unset and set to `none`, and read what its Edit and Write calls in the main checkout get.

## Why

The open work of R46, R54. Spec: f12-background-and-delegated-work R46, R54. The ticket deletes a worktree and a branch, so it is risk high, and the family's rule applies: clean up only owned resources.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R46, R54 name (existing).
- `ledger rows R39, R40 of the family are delivered` (from 16)
- `ledger rows R41, R43, R45 of the family are delivered` (from 17)
- `background Sessions pass -w through to Session startup and wait for attached approval` (from 40)
- `Session worktree creation applies the branch, folder, lock and settings of 22` (from 22)
- `an accepted ADR in docs/adr/ that records the folder where Ryuzi creates a worktree, the rule that names its branch and the reason text of its git lock` (from 22)
- `EnterWorktree and ExitWorktree change and restore the working directory` (from 25)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R46, R54 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given a running, a stopped and a crashed background Session, when `rm <id>` runs on a pipe, then stdout is `removed <short>` and exit status 0 for each, the Session leaves `agents --json --all` and `logs`, a running Session's processes end, and its transcript is kept. Given a Session that has a worktree, then stdout also holds the line `  worktree: “<path>”`, and the worktree folder and its branch are deleted. Given an unknown or removed id, then stderr holds `No session matching '<id>'` and the exit status is 1. Verify: an AS4 test (public Session operations in a temporary workspace and profile, then effects and process cleanup) against `tests/fixtures/background/rm-piped.json` and the `rmRunning` and `rmClean` entries of `tests/fixtures/background/bg-worktree-permission.json`.
- [ ] AC2 Given a stopped Session whose worktree holds an uncommitted file, when `rm <id>` runs, then the exit status is 1, stdout begins `kept <short> — its worktree is still at “<path>”` and carries the recorded lines that say why and how to go on, with `claude` replaced by Ryuzi's command name (ADR 0003), and nothing is deleted: the job stays `stopped`, and the worktree, its file and its branch stay. Verify: an AS4 test against the `rmDirty` entry of `tests/fixtures/background/bg-worktree-permission.json`.
- [ ] AC3 Given a stopped Session whose worktree holds a commit that no remote holds, then `rm <id>` refuses, and `rm <id> --discard-unpushed <commit>@<worktree-id>` and `rm <id> --force-remove-worktree <worktree-id>` each remove the Session, its worktree and its branch, as the recording shows. Verify: an AS4 test against a new recording of the reference that this ticket adds under `tests/fixtures/background/`. The recording is taken through the harness, in a repository the driver made, with a commit made in the stopped Session's worktree. The usage line of the reference's `rm` is `Usage: claude rm <id> [--discard-unpushed <commit>@<worktree-id>]` (chunk-06334fgv.js), and the recording shows the full line.
- [ ] AC4 Given a repository and a Session started with `--bg` and no `-w`, when `worktree.bgIsolation` is unset or `worktree`, then an Edit or Write call of the Session on a file in the main checkout is refused until EnterWorktree has been called, and after it the file is written inside the new worktree. Given `worktree.bgIsolation` set to `none` in `.ryuzi/settings.json`, then the same call writes the file in the main checkout. The two settings values are the comparator's (chunk-w5hzhzjk.js: `bgIsolation` is `worktree` or `none`, and `worktree` blocks Edit and Write in the main checkout until EnterWorktree is called). The refusal's short text, the tool results and the Session's state are those of a new recording of the reference. Verify: an AS4 test in a temporary profile and repository against a new recording of the reference that this ticket adds under `tests/fixtures/background/`.
- [ ] AC5 Given a Session started in the main checkout under `worktree.bgIsolation` `none`, when `rm <id>` runs, then no folder and no branch of the repository is deleted: `git worktree list` and `git branch --list` are the same before and after. Given a worktree or a branch that the Session did not create, then `rm` leaves it as it is. Verify: an AS4 test compares the repository's worktree list, branch list and files before and after, with the same new recording as AC4.
- [ ] AC6 The ledger rows of R46 and R54 in `ledger.md` read `delivered` with the tests of AC1 to AC5 as their proof and `—` as their ticket, or `partial` with a `gap:` that names what no recording shows (root spec, ledger states and D37). `make docs-index` was run and the changed `index.md` is committed. Verify: read the two rows, then `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS4 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change.

## Edge cases to pin

- `rm` while the Session still runs in its worktree: its processes end, and the worktree and branch are deleted as well (the `rmRunning` entry).

## Scope

Owns: background-rm, and the state and proof of the ledger rows of R46, R54.
Touches shared: the settings reader (the `worktree.bgIsolation` key acted on), the tool gate that refuses Edit and Write in the main checkout of a background Session.
Out of scope: `stop` and the conversation (17), the agent view's key that the `rmDirty` text names (19), and `--resume` listing a removed Session's conversation (not recorded).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/rm-piped.json; tests/fixtures/background/bg-worktree-permission.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.
- The folder, the branch rule and the lock text come from the ADR that 22 records. How the background service names processes, pipes and profile files is recorded by 16.

## Open questions

None.
