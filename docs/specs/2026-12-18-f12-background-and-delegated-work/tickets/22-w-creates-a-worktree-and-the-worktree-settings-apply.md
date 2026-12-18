---
id: f12-background-and-delegated-work/22
type: story
title: "-w creates a worktree and the worktree settings apply"
status: ready-for-agent
blocked_by: [16, 17, 18]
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

R56, R59 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: in a temporary git repository, run print mode with `-w <name>` and read the new worktree and branch. Then run `--bg -w <name> --permission-mode default "<prompt>"`, read `agents --json` showing `waiting`, and answer the prompt with `attach`.

## Why

The open work of R56, R59. Spec: f12-background-and-delegated-work R56, R59. This ticket is the first to create a worktree, so it also records where Ryuzi puts them, which the spec leaves to the builder ("Left to the builder"). Tickets 23, 24, 25 and 26 build on that record.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R56, R59 name (existing).
- The root help rows of `-w, --worktree [name]` and `--tmux` and the settings reader's known `worktree` key, which Ryuzi lists and does not act on (existing).
- `ledger rows R39, R40 of the family are delivered` (from 16)
- `ledger rows R41, R43, R45 of the family are delivered` (from 17)
- `ledger rows R44, R47 of the family are delivered` (from 18)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R56, R59 of the family are delivered`
- `an accepted ADR in docs/adr/ that records the folder where Ryuzi creates a worktree, the rule that names its branch and the reason text of its git lock`

## Acceptance criteria

- [ ] AC1 Given a git repository with one commit, when print mode runs with `-w c12wt` and a prompt, then the Session runs in a new git worktree on a new branch, both named as the ADR of AC5 says, and the run's output, exit status and the repository's `git worktree list --porcelain` and `git branch --list` after the run equal the new recording's apart from those names. The same holds for `-w` without a name, whose generated name the test normalises, and for `-w` in a folder that is no git repository, whose refusal or other outcome is the one the recording shows. Verify: an AS1 test (argv, pipes and a fresh profile, then bytes, exit status and the repository's effects) against a new recording of the reference that this ticket adds under `tests/fixtures/background/`. The recording runs the reference in print mode through the harness, with git on the probe's PATH and a repository the driver made, as the wave 9 entry of `research/register.md` did.
- [ ] AC2 Given a git repository and a running service, when `--bg -w c12wt --permission-mode default "Create the marker directory."` runs and the Model calls Bash with `mkdir marker`, then `agents --json` lists the Session with `cwd` the worktree, `status` `waiting`, `waitingFor` `permission prompt` and `state` `blocked`, and no `marker` exists. When a client started with `attach <id>` answers `Yes`, then `marker` exists inside the worktree and not in the main checkout. The dialog has no choice that switches to auto mode (ADR 0025), and the header rows of the screen name Ryuzi where the recording names the comparator (ADR 0003). Verify: an AS5 test (a second client attaches to the Session) in a temporary profile and repository, against the `waitingOnPermission`, `attach` and `afterApproval` entries of `tests/fixtures/background/bg-worktree-permission.json`, comparing the screen rows except those the two ADRs change.
- [ ] AC3 Given `worktree.symlinkDirectories` set to `["node_modules"]` in `.ryuzi/settings.json`, then a new worktree holds `node_modules` as a link to the main repository's folder and links nothing else. Given `worktree.sparsePaths` set to a list, then only the listed paths are checked out, through git's sparse checkout in cone mode. Given `worktree.baseRef` set to `head`, then the new branch starts at the local HEAD, so an unpushed commit is present. Given it unset or `fresh`, then the branch starts at `origin/<default-branch>` when the repository has an `origin`. The recording uses a second local repository as `origin` (file protocol, which the harness allows), and its settings sit in the comparator's own settings file, which Ryuzi reads at `.ryuzi/settings.json` (ADR 0005). Verify: an AS1 test, one case per setting, against a new recording of the reference that this ticket adds, taken in print mode with `-w`.
- [ ] AC4 Given `RYUZI_LAZY_WORKTREE=1` with `-w`, then the worktree is created when the new recording shows it is, and not before. The comparator's variable is `CLAUDE_CODE_LAZY_WORKTREE` (ADR 0004). Verify: an AS1 test, with the repository's state checked at the moments the recording names, against the same new recording, which adds this case.
- [ ] AC5 A new accepted ADR exists in `docs/adr/`, in the form of the existing records, naming `f12/R56` in its `Spec` line. It records the folder where Ryuzi creates a worktree, the rule that names its branch, and the reason text of its git lock (the recorded lock reads `claude session c12wt (pid N)`, so the product name is substituted). The tests of AC1 and AC2 assert these three values. Verify: `make docs-check` prints no failure for the ADR, and the ADR's three values equal the ones the tests of AC1 and AC2 assert.
- [ ] AC6 The ledger rows of R56 and R59 in `ledger.md` read `delivered` with the tests of AC1 to AC4 as their proof and `—` as their ticket, or `partial` with a `gap:` that names what no recording shows (root spec, ledger states and D37). `make docs-index` was run and the changed `index.md` is committed. Verify: read the two rows, then `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions, by the seam of each criterion: AS1 for the command line and the repository's effects, and AS5 for the Session that a second client reaches, in a temporary profile and repository.

## Edge cases to pin

- A worktree name that the recording refuses (for example one with a path separator): Ryuzi refuses it with the recorded text.
- `-w` when the branch name is already taken: Ryuzi follows the recorded outcome.

## Scope

Owns: worktree-cli, and the state and proof of the ledger rows of R56, R59.
Touches shared: the settings reader (the `worktree` key acted on), the `--bg` launch path of 16 (the `-w` flag is passed on to the Session).
Out of scope: `worktree.location` (deferred, R60), tmux (24), the worktree tools (25), the hook events `WorktreeCreate` and `WorktreeRemove` (F10), and `rm` and `worktree.bgIsolation` (23).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/bg-worktree-permission.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.
- Where Ryuzi puts worktrees and how its background service names processes, pipes and profile files is left to the builder (spec, "Left to the builder"). This ticket records the worktree part in the ADR of AC5, and 16 records the service part.
- The comparator's setting descriptions are in chunk-w5hzhzjk.js (`worktree`, `symlinkDirectories`, `sparsePaths`, `baseRef`).

## Open questions

None.
