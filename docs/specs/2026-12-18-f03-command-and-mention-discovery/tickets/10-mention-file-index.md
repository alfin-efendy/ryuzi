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

The @ file index applies `.ignore`, `.rgignore` and `respectGitignore` handles submodules as the reference does, and lists a symlink that leads outside the project, as the reference does. Demo path: put a name in `.ignore`, type `@` and see it left out.

## Why

Row R21 is partial: Ryuzi does not read `.ignore`, `.rgignore` or `respectGitignore`, and `respectGitignore: false` and submodules are unmeasured. The changelog of 2.1.354 says "Changed @-mentions to leave out some symlinks that lead outside the project; to attach one, add a `Read` allow rule for the file that it leads to". The recording shows that this is about what a submitted mention attaches, not about the list (`far-git`, `far-git-allow` in tests/fixtures/discovery/mention-ignore-rules-120x40.json). 2.1.353 fixed a list without files "when a folder in the project's `.claude` gives an I/O error". Spec: f03-command-and-mention-discovery R21.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The settings reader already knows the name `respectGitignore` and nothing else about it.
Produces (exact, because 13 builds on it):
- The @ file index, with its ignore rules, as the one source of file rows.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/discovery/mention-ignore-rules-120x40.json holds the ignore files, the setting in each place, a launch folder below the root, a submodule, symlinks and a junction with and without allow rules, and folders under `.claude/` that cannot be listed, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given a name in `.ignore` or `.rgignore`, in the repository root or in the launch folder, when `@` lists the index and a query is typed, then the name is left out as recorded, and a `!` pattern brings back a file as recorded (`ignore-git`, `below-git`). An ignore file in a folder between or below them is not read in a git repository; outside one, every folder's ignore file counts (`below-plain`). Verify: a test at the terminal seam compares the fixtures.
- [ ] AC3 Given `respectGitignore: false`, in the settings or in the profile's state file, then ignored files are offered as recorded, in a git repository and outside it. Outside a git repository a name in `.gitignore` is offered whatever the key says (`ignore-plain`). Given the key false in one and true in the other, the settings win (`ignore-git-settings-true-state-false`). Verify: a test at the terminal seam compares the fixtures.
- [ ] AC4 Given a repository with a submodule, then a query lists the submodule's tracked files as recorded. Its untracked files are not listed, also with the key false, and its own `.ignore` is not read (`submodule`, `submodule-false`). Verify: a test at the terminal seam compares the fixture.
- [ ] AC5 Given `respectGitignore: false`, then a name in `.ignore` is still left out. Verify: a test at the terminal seam compares the fixture.
- [ ] AC6 Given a symlink that leads outside the project, then the list offers it, with or without a `Read` allow rule for its target, also when the target looks like a secret (`links-git`, `links-plain`, `far-git`, `far-git-allow`). Given a link that leads inside, then it is offered. Verify: a test at the terminal seam compares the fixture; where the system lets no test make a symlink, the test says that it did not run.
- [ ] AC7 Given a folder that cannot be listed, then the other files are offered (`claude-commands-denied-plain`). Verify: a test with such a folder.
- [ ] AC8 The ledger row of R21 names the new tests as proof, and its gap says only what waits for 15 and for f07-context-and-memory/15. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Edge cases to pin

The reference's source settles these, and the recording of AC1 confirms them. Where a recording differs from this list, the recording wins.
- The ignore files are read from the repository root and from the launch folder: `[".ignore",".rgignore"]` in `chunk-bvx2hrjb.js`.
- In a git repository the listing is `git -c core.quotepath=false ls-files --recurse-submodules`, then the untracked files from `git ls-files --others --exclude-standard`, with `--others` alone when `respectGitignore` is false. The ignore files filter both.
- Outside a git repository the listing is the embedded ripgrep's `--files --follow --hidden`, with `--no-ignore-vcs` added when `respectGitignore` is false, and the folders `.git`, `.svn`, `.hg`, `.bzr`, `.jj` and `.sl` left out.
- `respectGitignore` is read from the settings, then from the profile's state file, and is true when neither names it (`s.respectGitignore??u.respectGitignore??!0`). The settings schema says that `.ignore` files are always respected.
- Paths are relative to the launch folder.
- In a git repository a symlink to a folder is one row without a separator, and a junction is listed with its files. Outside one, both are folders with their files (`links-git`, `links-plain`).
- A bare `@` lists the launch folder from disk and applies no ignore file (`ignore-git`, `ignore-plain`).
- The list also offers each Markdown file of `.claude/commands/` and `.claude/agents/` by its absolute path (`claude-folder-git`, `claude-folder-plain`).
- Outside a git repository the rows of one score can change their order from run to run.

## Scope

Owns: discovery/file-index.
Touches shared: the settings reader (one key, `respectGitignore`).
Out of scope: the `fileSuggestion` command (13), when the index is read again (15), and what a submitted mention sends, a symlink that leads outside included (f07-context-and-memory/15).

## Hints (may be stale)

The reference reads `[".ignore",".rgignore"]` in `chunk-bvx2hrjb.js`, which also holds the git and ripgrep listings. The settings schema line is in `chunk-w5hzhzjk.js`. The profile's state file is `.ryuzi.json` (ADR 0065).

## Open questions

None.
