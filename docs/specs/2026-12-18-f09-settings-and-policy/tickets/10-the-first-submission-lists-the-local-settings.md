---
id: f09-settings-and-policy/10
type: story
title: "The first submission lists the local settings file in the git excludes file"
status: ready-for-agent
blocked_by: []
covers: [R14]
areas: [settings/git-ignore]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: The first submission lists the local settings file in the git excludes file

## Outcome

The first submission of any kind in a trusted repository with a valid, untracked local settings file appends `**/.ryuzi/settings.local.json` to the git excludes file. Demo path: submit a first prompt in such a repository and compare the excludes file, the repository's status and the requests with the recording.

## Why

`tests/fixtures/settings/local-settings-git-ignore-first-submission-120x40.json` records the write after each kind of first submission, and the existing test covers a prompt in a folder that is not a repository, with git off the PATH. The recording's frames show the reference's own notices and panels, which F02, F03 and F04 own. Spec: f09-settings-and-policy R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a trusted repository (`git init`, one commit) whose valid local file `.ryuzi/settings.local.json` is untracked, with `git` on the PATH and no `.config/git` in the home folder, when the first submission is, in separate runs, a prompt that the Provider answers, `/status` closed with Esc, `/model` closed with Esc, an unknown command `/c09nothing`, or a prompt refused because no credential is connected, then `{home}\.config\git\ignore` is created with exactly `**/.ryuzi/settings.local.json` and a line feed. It does not exist before the Enter that submits, and `git status` no longer lists the file. Verify: a test at the shell seam compares the five cases of `tests/fixtures/settings/local-settings-git-ignore-first-submission-120x40.json`.
- [ ] AC2 Given the same repository and nothing submitted for 15 seconds, then Ctrl+C twice, the excludes file is not created, during the session or at exit. Verify: a test at the shell seam compares the case `nothing` of the fixture.
- [ ] AC3 Given each case of AC1 and AC2, then the exit status is 0, the three settings files are unchanged byte for byte, and the Provider receives one request for the answered prompt and none for the other cases (no title request, ADR 0007). Verify: a test at the shell seam compares those items of the fixture.
- [ ] AC4 The ledger row of R14 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out, and the files left on disk.

## Scope

Owns: settings/git-ignore.
Touches shared: none.
Out of scope: The print-mode case, which the existing test holds, and the write before an input error, which ADR 0045 withholds. The frames of the fixture: its header, footer, panels and notices are F02's, F03's and F04's and are not compared here. The timed suffix `← for agents` and the write's delay, which ADR 0015 leaves uncompared.

## Hints (may be stale)

The existing test is `the_first_prompt_lists_a_loading_local_settings_file_in_the_git_ignore_file` in `apps/cli/tests/terminal_shell.rs`.

## Open questions

None.
