---
id: f07-context-and-memory/29
type: story
title: "Enter on a Memory panel row opens the file in the editor"
status: ready-for-agent
blocked_by: [22]
covers: [R33]
areas: [memory/editor]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: Enter on a Memory panel row opens the file in the editor

## Outcome

Enter on a file row of the Memory panel creates the file empty when it is missing and opens it in the editor of `$VISUAL`, then `$EDITOR`, then `start /wait notepad`, the comparator's one fallback. The panel closes and prints the recorded result lines. Demo path: in an empty workspace with `$VISUAL` set to an editor stand-in, open `/memory`, press Enter on `User instructions`, and read the `Opened` line for the profile's `AGENTS.md`.

## Why

Ryuzi opens no editor, and ADR 0077 has editing built as the comparator builds it. Spec: f07-context-and-memory R33, D13.

## Interfaces

Consumes (exists at this ticket's base):
- The Memory panel lists a `User instructions` row and a `Project instructions` row even when neither file exists (from 22)
- The composer's editor choice `composer::editor_command`, which takes `$VISUAL`, then `$EDITOR`, then `start /wait notepad` (existing).
- The composer's editor launcher, which refuses a path with a cmd.exe metacharacter and waits on `code -w` and `subl --wait` (existing).
- The editor stand-in of the composer's Ctrl+G test, a command file that logs its arguments and exits (existing).
Produces (exact, because 30 builds on it):
- Enter on a Memory panel row closes the panel and prints the row's result as system lines under the `/memory` command, as `Opened <path>` is printed.

## Acceptance criteria

- [ ] AC1 Given the pinned comparator build run under the measuring rules of `AGENTS.md`, when Enter is pressed on an existing user file, a missing project file, a read-only file and a path with a cmd.exe metacharacter, with `$VISUAL` and `$EDITOR` both set, with `$EDITOR` alone, with an editor named `code`, and with an editor command that does not exist, interactive at 120x40, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/memory-panel-editor-120x40.json exists and `make docs-check` accepts it.
- [ ] AC2 Given `tests/fixtures/context/memory-panel-empty-120x40.json`, when Enter is pressed on the first file row of the empty workspace, then Ryuzi creates an empty 0-byte `AGENTS.md` in its profile, starts `$VISUAL` once with that path, shows the `Opened` line and the `Using $VISUAL` notice as recorded, and sends no Provider request. Verify: a test at the shell seam compares the fixture and the editor stand-in's calls.
- [ ] AC3 Given the new fixture, when Ryuzi runs the same cases, then the editor chosen, its arguments, a detached or foreground start, the read-only note, the refusal of the metacharacter path, the `Couldn't open` line and every other result line equal the recording. Verify: the same test compares the new fixture.
- [ ] AC4 Given neither `$VISUAL` nor `$EDITOR`, when Enter is pressed, then Ryuzi builds the fallback `start /wait notepad` with the file's path and the notice `To use a different editor, set the $EDITOR or $VISUAL environment variable.`, as the comparator's `resolve()` and row handler have them (chunk-fb4eb9r9.js, chunk-tbb2gk8r.js). Verify: a unit test of the editor choice that starts no process.
- [ ] AC5 The ledger row of R33 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen and the editor stand-in's calls, with the mock Provider recording what is sent. The fallback without an editor variable is a unit test, because a test opens no window and that fallback starts Notepad. The existing tests of the area stay as guards.

## Edge cases to pin

- An existing file is never rewritten: it is only checked for write access, and `EROFS`, `EACCES` or `EPERM` adds the read-only note.
- The editors named `code`, `cursor`, `windsurf`, `codium`, `subl`, `atom`, `gedit`, `notepad++` and `notepad` start detached, with no wait flag. Any other editor runs in the foreground with the alternate screen released.
- The memory launcher differs from the composer's in two places. The composer waits on `code -w` and `subl --wait`, and the memory launcher starts those editors detached without the flag. The composer refuses a path with a cmd.exe metacharacter with its own message, and the memory launcher returns false, so the panel prints the `Couldn't open` line.
- File names follow ADR 0026: Ryuzi creates and opens `AGENTS.md` where the recording shows `CLAUDE.md` (spec D13).

## Scope

Owns: memory/editor.
Touches shared: the Memory panel's Enter handling (from 22).
Out of scope: the `Auto-memory` switch and the `Open auto-memory folder` row (30), the `Auto-dream` row (31), the documentation link (ADR 0055, spec D14), and a host's override of the editor (ADR 0076). The safe-mode sentence of the `Opened` line is out of scope until Ryuzi has a safe mode, because `--safe-mode` is shown in help only.

## Hints (may be stale)

The comparator's row handler is in chunk-tbb2gk8r.js. Its editor choice, `resolve()`, and its launcher are in chunk-fb4eb9r9.js. Ryuzi's editor choice is `composer::editor_command` in `apps/cli/src/adapters/input/tui/composer.rs`, and its launcher, with the metacharacter refusal and `code -w`, is in `apps/cli/src/adapters/input/tui/editor.rs`. The editor stand-in to reuse is the one of `apps/cli/tests/terminal_composer.rs::composer_ctrl_g_edits_the_draft`. The existing panel tests are in `apps/cli/tests/terminal_compaction.rs`.

## Open questions

None.
