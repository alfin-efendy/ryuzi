---
id: f03-command-and-mention-discovery/10
type: story
title: "The @ file index reads ignore files and honours respectGitignore"
status: ready-for-agent
blocked_by: []
covers: [R21]
areas: [discovery/file-index]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: The @ file index reads ignore files and honours respectGitignore

## Outcome

The @ file index applies `.ignore`, `.rgignore` and `respectGitignore` handles submodules as the reference does, and leaves out a symlink that leads outside the project. Demo path: put a name in `.ignore`, type `@` and see it left out.

## Why

Row R21 is partial: Ryuzi does not read `.ignore`, `.rgignore` or `respectGitignore`, and `respectGitignore: false` and submodules are unmeasured. The changelog of 2.1.354 changes the list: "Changed @-mentions to leave out some symlinks that lead outside the project; to attach one, add a `Read` allow rule for the file that it leads to". 2.1.353 fixed a list without files "when a folder in the project's `.claude` gives an I/O error". Spec: f03-command-and-mention-discovery R21.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The settings reader already knows the name `respectGitignore` and nothing else about it.
Produces (exact, because 13 builds on it):
- The @ file index, with its ignore rules, as the one source of file rows.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the cases below is recorded in new fixtures under `tests/fixtures/discovery/`, in a git repository and outside it. The cases are a name in `.ignore`, a name in `.rgignore`, a `!` pattern in `.ignore` that names a file the `.gitignore` leaves out, `respectGitignore: false` set in the settings and set in the profile's state file, a launch folder below the repository root with an ignore file in each, a repository with a submodule, a tracked and an untracked symlink to a file and to a folder inside and outside the project, the same with an allow rule `Read(<target>)`, and a folder under `.claude/` that cannot be listed. Verify: manual: the fixtures exist, each records its `conditions` as the existing discovery fixtures do (the probe harness; git on `PATH` with `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0` and a logging `GIT_SSH_COMMAND` stub, product-parity D38), and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a name in `.ignore` or `.rgignore`, in the repository root or in the launch folder, when `@` lists the index and a query is typed, then the name is left out as recorded, and a `!` pattern brings back a file as recorded. Verify: a test at the terminal seam compares the fixtures.
- [ ] AC3 Given `respectGitignore: false`, in the settings or in the profile's state file, then ignored files are offered as recorded, in a git repository and outside it. Given the key false in one and true in the other, the settings win. Verify: a test at the terminal seam compares the fixtures.
- [ ] AC4 Given a repository with a submodule, then a query lists the submodule's tracked files as recorded. Verify: a test at the terminal seam compares the fixture.
- [ ] AC5 Given `respectGitignore: false`, then a name in `.ignore` is still left out. Verify: a test at the terminal seam compares the fixture.
- [ ] AC6 Given a symlink that leads outside the project, then the list leaves it out or offers it as recorded, and a `Read` allow rule for its target brings it back as recorded. Given a link that leads inside, then it is offered. Verify: a test at the terminal seam compares the fixture; where the system lets no test make a symlink, the test says that it did not run.
- [ ] AC7 Given a folder that cannot be listed, then the other files are offered. Verify: a test with such a folder.
- [ ] AC8 The ledger row of R21 names the new tests as proof, and its gap says only what waits for 15. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Edge cases to pin

The reference's source settles these, and the recording of AC1 confirms them. Where a recording differs from this list, the recording wins.
- The ignore files are read from the repository root and from the launch folder: `[".ignore",".rgignore"]` in `chunk-bvx2hrjb.js`.
- In a git repository the listing is `git -c core.quotepath=false ls-files --recurse-submodules`, then the untracked files from `git ls-files --others --exclude-standard`, with `--others` alone when `respectGitignore` is false. The ignore files filter both.
- Outside a git repository the listing is the embedded ripgrep's `--files --follow --hidden`, with `--no-ignore-vcs` added when `respectGitignore` is false, and the folders `.git`, `.svn`, `.hg`, `.bzr`, `.jj` and `.sl` left out.
- `respectGitignore` is read from the settings, then from the profile's state file, and is true when neither names it (`s.respectGitignore??u.respectGitignore??!0`). The settings schema says that `.ignore` files are always respected.
- Paths are relative to the launch folder.

## Scope

Owns: discovery/file-index.
Touches shared: the settings reader (one key, `respectGitignore`).
Out of scope: the `fileSuggestion` command (13), when the index is read again (15), and what a submitted mention sends, a symlink that leads outside included (f07-context-and-memory/15).

## Hints (may be stale)

The reference reads `[".ignore",".rgignore"]` in `chunk-bvx2hrjb.js`, which also holds the git and ripgrep listings. The settings schema line is in `chunk-w5hzhzjk.js`. The profile's state file is `.ryuzi.json` (ADR 0065).

## Open questions

None.
