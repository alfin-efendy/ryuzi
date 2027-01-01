---
id: f10-extensions-and-hooks/55
type: story
title: "CwdChanged and FileChanged run, and hooks choose the files to watch"
status: ready-for-agent
blocked_by: []
covers: [R19]
areas: [hooks/file-watch]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 55: CwdChanged and FileChanged run, and hooks choose the files to watch

## Outcome

CwdChanged runs when the working folder changes, and FileChanged runs when a file changes that its matcher or a hook's `watchPaths` names. Demo path: configure a FileChanged hook with the matcher `.envrc`, edit that file in a running shell and read the hook log.

## Why

Nothing records the two events and Ryuzi runs neither. They share the list of watched files, which makes them a story of their own beside 12. Spec: f10-extensions-and-hooks R19.

Static reading of the reference, which the recording confirms or corrects (chunk-j0xdkw92.js):

- CwdChanged gets `old_cwd` and `new_cwd`, FileChanged gets `file_path` and `event` (`change`, `add` or `unlink`). Both get the environment file, whose exports later Bash commands see.
- FileChanged's matcher names the files to watch in the current folder, such as `.envrc|.env`.
- `hookSpecificOutput.watchPaths`, a list of absolute paths, sets what FileChanged watches. The answers of SessionStart, CwdChanged and FileChanged may carry it.

The changelog fixed four faults that Ryuzi does not copy: FileChanged stopped "after a Bash command ended in a folder outside the project" (2.1.353), both hooks were skipped with a read-only profile folder (2.1.354), typing froze "when a hook's `watchPaths` names a huge folder" (2.1.347), and the program froze when thousands of watched files changed (2.1.341).

## Interfaces

Consumes (exists at this ticket's base):
- The command hook runner (existing), and the Session's working folder, which a Bash `cd` inside the workspace changes (existing).
- The move of a Session to another folder by `/cd`, which `f07-context-and-memory/13` builds, a ticket of another spec.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in the shell and in print mode, when a CwdChanged and a FileChanged hook log their input, then these cases are recorded: a Bash `cd` into a folder of the project, one that ends outside it, and `/cd`; a change, a creation and a deletion of a file that the matcher names and of one it does not name; `watchPaths` from a SessionStart, a CwdChanged and a FileChanged hook, with a file, a folder and a path that does not exist; a line that a hook appends to the environment file, and the Bash command after it; and exit codes 1 and 2. The hooks start a shell, so the runs are made outside the harness's sandbox, as that file says. Verify: the new fixtures tests/fixtures/extensions/file-and-folder-hooks-print.json and tests/fixtures/extensions/file-and-folder-hooks-120x40.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given a change of the working folder by Bash, then CwdChanged runs once with the recorded input. Given `/cd`, then the same holds as soon as `f07-context-and-memory/13` has built it. Verify: a test at AS1 compares the Bash cases, and one at AS2 the `/cd` case.
- [ ] AC3 Given a FileChanged hook with a matcher, then it runs for the three kinds of change of a file that the matcher names, within the recorded time, and for no other file. Verify: a test at AS2 for each kind compares the fixture.
- [ ] AC4 Given `watchPaths` from any of the three events, then FileChanged watches those paths from then on, and the earlier list is replaced or extended as the fixture shows. Verify: a test at AS2 for each event.
- [ ] AC5 Given a Bash command that ended outside the project, then the files of the matcher are still watched. Verify: a test at AS2 changes the file after such a command.
- [ ] AC6 Given `RYUZI_ENV_FILE` (the reference's `CLAUDE_ENV_FILE`, ADR 0004), then both hooks get it, its old lines are kept or dropped as recorded, and both hooks also run when the profile folder cannot be written. Verify: a test at AS1 reads the variable and the file.
- [ ] AC7 Given `watchPaths` that names a folder of 50,000 files, or 5,000 watched files that change at once, then a key typed in the composer shows within one second. Verify: a test at AS2 measures the time from the key to the cell.
- [ ] AC8 The ledger row of R19 cites the new fixtures and tests and loses these two events from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 on conhost for the watch in a running shell, and AS1 for print runs, with a temporary profile and workspace. A hook comes from the user's settings or from a trusted workspace (ADR 0052).

## Edge cases to pin

- A file that a FileChanged hook itself writes starts the hook again or not, as recorded, and never without end.
- A watched path outside the workspace is watched, and its content is never read by Ryuzi.

## Scope

Owns: hooks/file-watch.
Touches shared: none.
Out of scope: ConfigChange, InstructionsLoaded, DirectoryAdded and MessageDisplay (12), and `/cd` itself (`f07-context-and-memory/13`).

## Hints (may be stale)

`crates/ryuzi-engine/src/adapters/output/commands/watch.rs` polls the skill and command folders away from the terminal thread, with a settle time. The same way of polling fits here.

## Open questions

None.
