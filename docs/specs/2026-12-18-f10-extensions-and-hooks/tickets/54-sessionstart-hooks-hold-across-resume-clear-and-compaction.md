---
id: f10-extensions-and-hooks/54
type: story
title: "SessionStart hooks hold across resume, clear and compaction"
status: ready-for-agent
blocked_by: [08]
covers: [R9]
areas: [hooks/session-files]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 54: SessionStart hooks hold across resume, clear and compaction

## Outcome

What a SessionStart hook sets up stays right for the Session's whole life: its variables are not written twice, its message shows after `/clear`, and an instruction file it creates is read. Demo path: start with a hook that appends one line to the environment file, resume twice and print the file.

## Why

The changelog fixed five faults around this hook. ADR 0103 says that a fixed fault is not copied, and Ryuzi's code has or may have each of them. Spec: f10-extensions-and-hooks R9.

- 2.1.347: hooks "that append to `CLAUDE_ENV_FILE` adding the same lines at every resume and compaction". Ryuzi gives the hook the same file of `session-env/<session>/` at every event and never empties it.
- 2.1.347: "`SessionStart` hook messages not showing after `/clear`". After `/clear` Ryuzi puts the notices of hooks that could not run into the transcript, and nothing of what the hook printed.
- 2.1.345: "a CLAUDE.md that a `SessionStart` hook creates not being read". Ryuzi reads the instruction files when it assembles the Session, before the hook runs.
- 2.1.345: a wrong project folder in the hooks of a project's settings after `/cd`. Ryuzi names the launch folder in `RYUZI_PROJECT_DIR` for the Session's whole life.
- 2.1.354: the hook being skipped "when the config folder is read-only". Ryuzi runs a hook of a settings file all the same. A plugin's hook does not start when its data folder cannot be made.

## Interfaces

Consumes (exists at this ticket's base):
- SessionStart with the sources resume in print mode and compact in the shell (from 08).
- The environment file that a SessionStart hook gets in `RYUZI_ENV_FILE` (existing). Its effect on Bash commands is `f08-actions-and-tools/03`, a ticket of another spec.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a SessionStart hook appends one `export` line to its environment file and prints a message, then the file's content and name, the value a Bash call sees, the transcript rows and the first request are recorded at start-up, after `--resume`, after `/clear` and after `/compact`. Further cases: a hook that creates the project's instruction file at start-up, in print mode and in the shell; a profile folder that cannot be written, with a hook of the user's file and one of a plugin; and a project hook that prints its project folder before and after `/cd` into another project. The hooks start a shell, so the runs are made outside the harness's sandbox, as that file says. Verify: the new fixtures tests/fixtures/extensions/session-start-life-print.json and tests/fixtures/extensions/session-start-life-120x40.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given a hook that appends a line to `RYUZI_ENV_FILE`, when the Session is resumed twice and compacted once, then the file holds the line as often as the fixture shows, and never once for each event. Verify: a test at AS1 reads the file after each run.
- [ ] AC3 Given `/clear` in the shell, then the hook's message shows in the recorded row. Verify: a test at AS2 compares the fixture.
- [ ] AC4 Given a hook that creates `AGENTS.md` in the workspace (the reference's `CLAUDE.md`, ADR 0026), then the first request of that Session carries its text as recorded, in print mode and in the shell. Verify: a test at AS1 and one at AS2 compare the requests.
- [ ] AC5 Given a profile folder that cannot be written, then the SessionStart hooks of the settings files and of a plugin run, and the notices are those of the fixture. Verify: a test at AS1 with a read-only profile.
- [ ] AC6 The ledger row of R9 cites the new fixtures and tests and loses these faults from its gap. The project folder after `/cd` stays in the gap until `f07-context-and-memory/13` has built `/cd`, and the recorded case is then compared there. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 for print runs on one profile, and AS2 on conhost for `/clear`, `/compact` and the instruction file in the shell.

## Edge cases to pin

- A hook that writes its file anew with `>` keeps its result at every event.
- Two SessionStart hooks keep one file each, as `tests/fixtures/extensions/session-start-env-file-print.json` records for one.

## Scope

Owns: hooks/session-files.
Touches shared: the order in which the Session's assembly reads the instruction files (F07).
Out of scope: when each source fires (08, 45, 46), what the environment file does to a Bash command (`f08-actions-and-tools/03`), and the same file for CwdChanged and FileChanged (55) and Setup (11).

## Hints (may be stale)

`run` in `crates/ryuzi-engine/src/adapters/output/hooks.rs` names the file `sessionstart-hook-{index}.sh`. `Handler::run` there makes the plugin's data folder before it starts the hook.

## Open questions

None.
