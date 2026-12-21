---
id: f12-background-and-delegated-work/22
type: story
title: "-w creates a worktree and the worktree settings apply"
status: ready-for-agent
blocked_by: []
covers: [R56, R59]
areas: [worktree-cli]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: -w creates a worktree and the worktree settings apply

## Outcome

A Session can work on its own branch. Demo path: run print mode with `-w c12wt` in a temporary repository and inspect its working directory, branch and settings.

## Why

The open work of R56, R59. Spec: f12-background-and-delegated-work R56, R59. This ticket is the first to create a worktree, so it also records where Ryuzi puts them, which the spec leaves to the builder ("Left to the builder"). Tickets 23, 24, 25 and 26 build on that record.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R56, R59 name (existing).
- The root help rows of `-w, --worktree [name]` and `--tmux` and the settings reader's known `worktree` key, which Ryuzi lists and does not act on (existing).
Produces (exact, because later tickets and the ledger build on it):
- `Session worktree creation applies the branch, folder, lock and settings of 22`
- `an accepted ADR in docs/adr/ that records the folder where Ryuzi creates a worktree, the rule that names its branch and the reason text of its git lock`

## Acceptance criteria

The former AC2 is now ticket 40. The remaining numbers keep their original references.

- [ ] AC1 Given a git repository with one commit, when print mode runs with `-w c12wt` and a prompt, then the Session runs in a new git worktree on a new branch, both named as the ADR of AC5 says, and the run's output, exit status and the repository's `git worktree list --porcelain` and `git branch --list` after the run equal the new recording's apart from those names. The same holds for `-w` without a name, whose generated name the test normalises, and for `-w` in a folder that is no git repository, whose refusal or other outcome is the one the recording shows. Verify: an AS1 test (argv, pipes and a fresh profile, then bytes, exit status and the repository's effects) against a new recording of the reference that this ticket adds under `tests/fixtures/background/`. The recording runs the reference in print mode through the harness, with git on the probe's PATH and a repository the driver made, as the wave 9 entry of `research/register.md` did.
- [ ] AC3 Use `chunk-w5hzhzjk.js`, `worktree`, for the setting forms. Given `worktree.symlinkDirectories` set to `["node_modules"]` in `.ryuzi/settings.json`, then a new worktree holds `node_modules` as a link to the main repository's folder and links nothing else. Given `worktree.sparsePaths` set to a list, then only the listed paths are checked out, through git's sparse checkout in cone mode. Given `worktree.baseRef` set to `head`, then the new branch starts at the local HEAD, so an unpushed commit is present. Given it unset or `fresh`, then the branch starts at `origin/<default-branch>` when the repository has an `origin`. The recording uses a second local repository as `origin` (file protocol, which the harness allows), and its settings sit in the comparator's own settings file, which Ryuzi reads at `.ryuzi/settings.json` (ADR 0005). Verify: an AS1 test, one case per setting, against a new recording of the reference that this ticket adds, taken in print mode with `-w`.
- [ ] AC4 Given `RYUZI_LAZY_WORKTREE=1` with `-w`, then the worktree is created when the new recording shows it is, and not before. The comparator's variable is `CLAUDE_CODE_LAZY_WORKTREE` (ADR 0004). Verify: an AS1 test, with the repository's state checked at the moments the recording names, against the same new recording, which adds this case.
- [ ] AC5 A new accepted ADR exists in `docs/adr/`, in the form of the existing records, naming `f12/R56` in its `Spec` line. It records the folder where Ryuzi creates a worktree, the rule that names its branch, and the reason text of its git lock (the recorded lock reads `claude session c12wt (pid N)`, so the product name is substituted). Use `expected.launch.worktree` of `bg-worktree-permission.json` for the recorded layout and lock. The tests of AC1 assert these three values. Verify: `make docs-check` prints no failure for the ADR, and the ADR's three values equal the ones the tests of AC1 assert.
- [ ] AC6 Keep R56 `partial` with the Session tests, naming 40 for the background permission case. Record proof for R59 with 22 as ticket. Mark it delivered only where all settings are proven. Name any missing setting or F10 dependency in a partial gap. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). In the case's `env`, add Git's `cmd` directory to the harness PATH, set `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0` and point `GIT_SSH_COMMAND` at a logging stub that exits 255. Check it never runs (product-parity/D38, register wave 9). Seed commits and local repositories in `prepare`. Include the two name cases below. Compare the captured git metadata for the lock and branch while present.

AS1 compares print output and repository effects. Compare first-request cwd and the final repository with and without a tool call for AC4. If those observations cannot locate creation, keep timing in R56's gap.

## Edge cases to pin

- Record a name containing a path separator and compare acceptance or refusal and any resulting path.
- `-w` when the branch name is already taken: Ryuzi follows the recorded outcome.

## Scope

Owns: worktree-cli, and the state and proof of the ledger rows of R56, R59.
Touches shared: Session startup and the worktree settings reader. Ticket 40 passes the options through the service.
Out of scope: `worktree.location` (deferred, R60), tmux (24), the worktree tools (25), the hook events `WorktreeCreate` and `WorktreeRemove` (F10), and `rm` and `worktree.bgIsolation` (23).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/bg-worktree-permission.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.
- Where Ryuzi puts worktrees and how its background service names processes, pipes and profile files is left to the builder (spec, "Left to the builder"). This ticket records the worktree part in the ADR of AC5, and 16 records the service part.
- The comparator's setting descriptions are in chunk-w5hzhzjk.js (`worktree`, `symlinkDirectories`, `sparsePaths`, `baseRef`).

## Open questions

None.
