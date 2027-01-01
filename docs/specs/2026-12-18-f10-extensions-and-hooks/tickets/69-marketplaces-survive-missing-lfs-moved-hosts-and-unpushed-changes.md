---
id: f10-extensions-and-hooks/69
type: story
title: "Marketplaces survive missing Git LFS, moved hosts and unpushed changes"
status: ready-for-agent
blocked_by: []
covers: [R56, R57, R59]
areas: [plugins/marketplace-faults]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 69: Marketplaces survive missing Git LFS, moved hosts and unpushed changes

## Outcome

Adding, updating and removing a marketplace works where git expects Git LFS, where Bitbucket moved its SSH host and where the user changed files in the marketplace's folder, and a removal says what it could not delete. Demo path: change a file in a cloned marketplace, run `plugin marketplace update` and find the change in the profile's `plugins/.trash`.

## Why

The changelog fixed these faults since 2.1.337, and Ryuzi's code has each of them. Spec: f10-extensions-and-hooks R56, R57, R59.

- 2.1.353: installs and updates failed "when git is set up for Git LFS but `git-lfs` is missing; installs now say when files came as LFS pointers". Ryuzi's clone runs the user's LFS filter. The reference never downloads LFS content (chunk-w5hzhzjk.js, `skipLfs`).
- 2.1.345 and 2.1.346: Bitbucket moved SSH from bitbucket.org to ssh.bitbucket.org, and a computer may trust only one of the two. The strings of 2.1.358: `Claude Code tried both. If this works in your terminal, use ssh.bitbucket.org in the address`. Ryuzi tries the address it was given.
- 2.1.348: an update deleted "your own unpushed changes in the marketplace's folder; they now go to `~/.claude/plugins/.trash` for a while". Ryuzi deletes the old folder.
- 2.1.346 and 2.1.347: `plugin uninstall`, `plugin prune` and the removal of a marketplace warn when a plugin's options or secrets may not have been deleted, "with what to do next". Ryuzi says it in the JSON of `plugin uninstall` only.
- 2.1.340: "Changed plugin downloads to fail when git can't apply an address rewrite (`insteadOf`) from your git template".

## Interfaces

Consumes (exists at this ticket's base):
- The clone, the refresh and the removal of a marketplace, and `plugin uninstall` and `plugin prune` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with git as product-parity D38 sets it, then these cases are recorded: a `file` marketplace with a file under LFS, with the LFS filter in the git configuration and no `git-lfs`, for an add, an update and an install; a marketplace at `git@bitbucket.org:owner/repo.git` with a logging stand-in for ssh that refuses one host, then the other, then both; an update of a clone with a changed file, a new file and an unpushed commit, and one without a change; a user settings file that cannot be written during `plugin uninstall`, `plugin prune --yes` and `plugin marketplace remove`; and a git template with an `insteadOf` that git cannot apply. Verify: the new fixture tests/fixtures/extensions/plugin-marketplace-faults-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the LFS filter without `git-lfs`, then the add, the update and the install work, the file is the pointer, and the recorded note says so. Given `git-lfs` is there, then no LFS content is downloaded either. Verify: a test at AS1 for both compares the file and stdout.
- [ ] AC3 Given a Bitbucket address, then both hosts are tried in the recorded order, and when both refuse, the recorded words name the other host. Verify: a test at AS1 reads the log of the stand-in.
- [ ] AC4 Given a clone with changes of the user's own, when it is updated, then the old folder is in the profile's `plugins/.trash` under the recorded name, and it is deleted after the recorded time. Without a change nothing is kept. Verify: a test at AS1 for each kind of change, and one with a moved clock.
- [ ] AC5 Given options that could not be deleted, then `plugin uninstall`, `plugin prune` and `plugin marketplace remove` end as recorded with the warning and its advice, on stderr and in `--json`. Verify: a test at AS1 for each command.
- [ ] AC6 Given the git template of the fixture, then the fetch is refused with the recorded words. Verify: a test at AS1.
- [ ] AC7 The ledger rows of R56, R57 and R59 cite the new fixture and tests and lose these gaps. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: runs with repositories on disk and a stand-in for ssh, observed through the profile's files, stdout, stderr and the exit status.

## Edge cases to pin

- The same rules hold for a worktree's fetch only where F12 says so: this ticket changes the git of marketplaces and plugins.
- An update that is stopped while it moves the old folder leaves the old marketplace in use.
- A secret that the protected store could not delete is told the same way once 29 stores secrets.

## Scope

Owns: plugins/marketplace-faults.
Touches shared: `crates/ryuzi-engine/src/adapters/output/plugins/fetch.rs` and the removal code.
Out of scope: the same warning in the `/plugin` panel (71), a marketplace whose file is broken after an update (63), and plugins that come from a repository of their own (65).

## Hints (may be stale)

`Fresh::take_the_place_of` deletes what was there. `clean_up` in `crates/ryuzi-engine/src/adapters/output/plugins/remove.rs` returns whether options are left, and `prune` and `uninstall_market` drop that answer.

## Open questions

None.
