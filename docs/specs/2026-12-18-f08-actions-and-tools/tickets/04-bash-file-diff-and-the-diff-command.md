---
id: f08-actions-and-tools/04
type: story
title: "The Bash file diff and /diff show what the reference shows"
status: ready-for-agent
blocked_by: []
covers: [R6, R44]
areas: [diffs]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: The Bash file diff and /diff show what the reference shows

## Outcome

With `bashEditDiffEnabled` or `RYUZI_BASH_EDIT_DIFF` the Bash tool shows a diff of the files a command changed, and `/diff` shows the uncommitted changes and the diff of each Turn, inline and in a panel that the recorded keys move through. Demo path: run a command that edits a file with the setting on, then run `/diff`, move through the panel, and compare each screen with its recording.

## Why

Nothing records either diff, and Ryuzi shows none and has no `/diff` command. Spec: f08-actions-and-tools R6, R44.

Names, by [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md): `CLAUDE_CODE_BASH_EDIT_DIFF` becomes `RYUZI_BASH_EDIT_DIFF`, and Ryuzi never reads the `CLAUDE_` name. A recording sets the comparator's name, and a Ryuzi test sets the Ryuzi name. `bashEditDiffEnabled` is a settings key and keeps its name.

The comparator's description of the setting (`chunk-w5hzhzjk.js`): the default is off, except in the auto and bypassPermissions modes when the Bash tool handles file edits or the Model's configuration turns it on, and a PostToolUse hook of the Bash tool gets the changed-file list in `tool_response`. Only user, flag or policy settings can turn it on in the other modes.

`CLAUDE_CODE_DIFF_COPY_ROOT` is not built here. The comparator reads it only in a remote Session of the kind `byoc` whose runner has declared a nested-repository diff (`chunk-hwq81jh1.js`, function `ae`, and `chunk-wq4xtgxt.js`, functions `GUe` and `Rf`). A local Session puts the copy in the ordinary temporary folder and removes it when the diff is done, so a run cannot show the variable's effect. Ryuzi has no remote Sessions until its own hosts exist ([ADR 0076](../../../adr/0076-wait-for-ryuzis-own-hosts-for-capabilities-that-need-a-host-or-the-vendors-services.md)).

Keys: [F02](../../2026-12-18-f02-terminal-interaction/spec.md) owns the default key of each `diff:*` action and the keybindings file, and cites the effect of the diff panel from this family (its spec, R57 and the note on actions whose effect is another family's). This ticket builds the effects `diff:nextSource`, `diff:previousSource`, `diff:nextFile`, `diff:previousFile`, `diff:viewDetails`, `diff:back` and `diff:dismiss` in the panel, driven by the default keys as the recording shows them. Rebinding them is F02's.

## Interfaces

Consumes (exists at this ticket's base):
- The command registry and the shell's panels (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference is recorded as fixtures, by the measuring rules of `AGENTS.md`: (a) a Bash command that edits a file in a git repository, with `bashEditDiffEnabled` true, with `CLAUDE_CODE_BASH_EDIT_DIFF` set, with neither in the default mode and with neither in bypassPermissions, in the shell and in print mode, with a PostToolUse hook that records its input; (b) `/diff` inline and in the panel with uncommitted changes and two Turns that edited files, with the keys that move between sources and files, open the details, go back and dismiss. A Bash command cannot run inside the harness sandbox (`TASK-HEADER.md`, the section on cases in which the comparator starts a shell), so the pull request names the run made outside it. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the setting or `RYUZI_BASH_EDIT_DIFF` and a command that changes a file, then the diff the Bash tool shows and the changed-file list in the PostToolUse hook's input equal the recording, and with neither the diff is shown where the recording shows it. Given `CLAUDE_CODE_BASH_EDIT_DIFF` and `RYUZI_BASH_EDIT_DIFF` unset, then no diff is shown. Verify: a test at the shell seam compares the fixture of the diff, and a test at the print seam compares the hook's input.
- [ ] AC3 Given uncommitted changes and two Turns that edited files, when `/diff` runs inline and in the panel, then the grid equals the recordings. Given the panel is open and each recorded key is pressed, then the source, the file, the details, the return and the dismissal follow the recording. Verify: a test at the shell seam compares the fixtures.
- [ ] AC4 The ledger row of R6 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. The row of R44 has the state `partial`, with the new tests as proof and the gap that `CLAUDE_CODE_DIFF_COPY_ROOT` has no counterpart until Ryuzi has remote Sessions, with the reason above. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider. The hook's input in AC2 is read at AS1, in a print run.

## Scope

Owns: diffs.
Touches shared: the command registry (one entry).
Out of scope: the default keys and the keybindings file of the diff context (F02), `/rewind` and the restore of files (F06), and the copy root for a remote Session.

## Open questions

None.
