---
id: f09-settings-and-policy/19
type: story
title: "A tracked local settings file is recorded in the profile"
status: ready-for-agent
blocked_by: []
covers: [R39]
areas: [trust/tracked-local]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: A tracked local settings file is recorded in the profile

## Outcome

When git tracks the local settings file of a workspace, a print run records `localSettingsSeenGitTracked: true` in that workspace's entry of the global state file, as the recording shows. Demo path: run a print run in a repository that tracks `.ryuzi/settings.local.json`, then read `projects` in the state file.

## Why

Ryuzi drops the grants of such a file in an untrusted workspace and prints the notice (delivered, `print_tracked_local_grants_need_trust`), but it never writes the record that `additional-directories-git-tracked-local-print.json` shows, and no test compares it. Spec: f09-settings-and-policy R39.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The global state file `.ryuzi.json` (`crates/ryuzi-engine/src/adapters/output/profile.rs`, in `RYUZI_CONFIG_DIR` when it is set and otherwise in the home directory), its locked update, and Ryuzi's check of whether git tracks the local file exist.
Produces:
- The member `localSettingsSeenGitTracked` of a `projects` entry.

## Acceptance criteria

- [ ] AC1 Given the seven cases of `tests/fixtures/settings/additional-directories-git-tracked-local-print.json` (print runs, with the local file committed, staged or untracked, in a trusted or untrusted workspace; in the case with a project file as well; and the text and stdin forms), when the run ends, then the global state file holds the entry that the case names under `projects`:
  - when git tracks the local file, committed or staged, the entry of the workspace has `localSettingsSeenGitTracked` true;
  - in an untrusted workspace the entry is made, with `hasTrustDialogAccepted` false;
  - in a trusted workspace the existing entry keeps `hasTrustDialogAccepted` true and gains the member;
  - when the local file is untracked, no entry is made and the state file is not created.
  The members of the comparator's default entry that Ryuzi does not read (`allowedTools`, `mcpContextUris`, `mcpServers`, `enabledMcpjsonServers`, `disabledMcpjsonServers`, `hasClaudeMdExternalIncludesApproved`, `hasClaudeMdExternalIncludesWarningShown`) are not written and not compared. Every other member of the state file stays as it was, and the settings files, the repository and the home excludes file do not change.
  Verify: a test at the print seam runs the seven cases and compares the `projects` entry, the stderr notice (`.claude` becomes `.ryuzi`, `Claude Code` becomes `Ryuzi`, the state file is named `.ryuzi.json`; ADR 0003, ADR 0004, ADR 0005) and the stdout with the fixture. `print_tracked_local_grants_need_trust` may carry the new assertion for the cases it already runs, but the text and stdin forms are new runs.
- [ ] AC2 The reference build 2.1.358 is recorded with a state file that holds the record and a start in which git is missing from `PATH`, with the local file tracked and with it taken out of the index since. Given the same two starts, then Ryuzi applies or drops the file's grants as recorded. Verify: a test at the print seam compares the new fixture.
- [ ] AC3 The ledger row of R39 in `ledger.md` reads `delivered`, names the new tests in its proof cell, has no gap text and keeps `f09-settings-and-policy/19` in its ticket cell. Verify: read the row; `make docs-check` prints no failure for the family folder, and `make docs-index` has been run and its `index.md` committed.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk (AS4: the state file is read after the run).

## Edge cases to pin

- A state file that already holds the member for the workspace is not rewritten (the reference returns its state unchanged then, `W` in `chunk-hsgr4623.js`).
- The key of the entry is the one that print mode's trust check uses (`print_key` in `profile.rs`). The recording runs only in a workspace that is its own repository root, so a workspace in a subfolder of a repository is not measured and its key is not pinned.
- By the source, the reference counts an indeterminate state as tracked in one place and as untracked in another. AC2 settles which one a print run uses.
- An existing test that expects no state file after an untrusted print run must keep doing so unless the local file is tracked.

## Scope

Owns: trust/tracked-local.
Touches shared: the state file's update function in `profile.rs`, which the trust record and the external imports answer (ADR 0043) also use.
Out of scope: the trust dialog (delivered), the interactive start (the reference's own condition for writing the record when a shell starts is not measured).

## Hints (may be stale)

The reference writes the record in `chunk-hsgr4623.js` (`W`, called from `sko` when the local file is tracked) and reads it in the same file (`U`). The existing test builds its repositories with `git init` and `git add` in `tool_loop.rs`.

## Open questions

None.
