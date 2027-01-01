---
id: f08-actions-and-tools/40
type: story
title: "Bash starts with the user's aliases, functions and PATH"
status: ready-for-agent
blocked_by: []
covers: [R60]
areas: [bash/start-files]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: Bash starts with the user's aliases, functions and PATH

## Outcome

A Bash command of the Model finds what the user's own Git Bash finds: the aliases, the functions, the shell options and the `PATH` that `~/.bashrc` or a login file sets. Demo path: define an alias in `~/.bashrc`, call it in a print run, and read its output.

## Why

Ryuzi starts `bash -c` without any start file (`spawn_to` in `crates/ryuzi-engine/src/adapters/output/tools.rs`), so a tool that only a start file puts on the path is "command not found". No row of the spec named this. Spec: f08-actions-and-tools R60.

Static reading of 2.1.337, which the recording confirms or corrects (`chunk-19h2agpx.js`, "Looking for shell config file"): at its first command a Session starts the user's shell once as a login shell, writes its functions, aliases, options and `PATH` to a file in the profile's `shell-snapshots` folder, and sources that file before each command. Without a start file it writes its own defaults. A snapshot that fails is left out.

Faults that later versions mended, which Ryuzi must not build in:

- 2.1.348: commands that ran in the wrong folder when a start file changes the folder.
- 2.1.353: commands that never ran where a login file such as `~/.bash_profile` starts another shell with `exec`, and `module load` and `spack load` that failed with "command not found".

## Interfaces

Consumes (exists at this ticket's base):
- The start of a command through Git Bash with the selected home folder (existing).
- The profile folder and its cleaning at the end of a Session (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/authorization/bash-start-files-print.json, with a home folder of the run: no start file; a `.bashrc` with an alias, a function, `shopt`, an exported and an unexported variable and a longer `PATH`; the same in `.bash_profile`; a start file that prints text, one that changes the folder, one that ends with `exec bash`, one that fails, and one that does not end. Each case records what a command sees, the files in the profile's folder during and after the run, and the time to the first result. A command that really runs is recorded outside the harness sandbox, as `TASK-HEADER.md` describes. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given each start file of AC1, then a command of the Model sees the aliases, functions, options and `PATH` that the recording shows, and nothing that it does not show. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given a start file that changes the folder, prints text or starts another shell, then each command runs in the Session's folder, its output holds none of the start file's text, and it runs at all. Verify: a test at the print seam for each.
- [ ] AC4 Given a start file that fails or does not end, then the first command runs within the recorded time without it. Verify: a test at the print seam.
- [ ] AC5 Given the end of the Session, then the files that Ryuzi made for this are left or removed as recorded, and none holds a credential that an environment variable carries. Verify: a test reads the profile folder.
- [ ] AC6 Given a monitor, a background command and a sub-agent's command, then they start the same way. Given a hook, a status line command or a git call of Ryuzi's own, then it starts as today. Verify: a test for each.
- [ ] AC7 The ledger row of R60 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Edge cases to pin

- A command decided as read-only (26) must not become another program through an alias: the recording shows how the reference treats an alias named `ls`.
- `RYUZI_SHELL` and the other shell variables (03) choose the shell whose start file is read.

## Scope

Owns: bash/start-files.
Touches shared: the start of a shell (03 and 30 also change it).
Out of scope: zsh and other shells of macOS and Linux (further platforms phase), PowerShell's profile (11), and `CLAUDE_ENV_FILE` (03).

## Open questions

None.
