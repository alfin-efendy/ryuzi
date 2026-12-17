---
id: f13-host-handoff/02
type: story
title: "A copy takes the reference's paths and names them in its notice"
status: ready-for-agent
blocked_by: []
covers: [R3]
areas: [clipboard/copy-paths]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: A copy takes the reference's paths and names them in its notice

## Outcome

Any copy writes to the native clipboard, the tmux buffer inside tmux, an OSC 52 sequence and a temporary file as the reference does, and its notice names the path the reference reports. Demo path: run a copy in a plain conhost terminal and compare its notice and bytes with the recording.

## Why

Nothing records the order of the copy paths, the OSC 52 bytes, the temporary file or the notices, and Ryuzi writes only the Windows clipboard. Spec: f13-host-handoff R3.

## Interfaces

Consumes (exists at this ticket's base):
- The Windows clipboard writer of the export dialog and the sign-in screen (existing).
Produces (exact, because 03 and 04 build on it):
- `copy_text(text, file_name) -> CopyNotice`, the one copy path that every copy of Ryuzi goes through, where `CopyNotice` names `native`, `tmux`, `osc52` or `none` and the temporary file.

## Acceptance criteria

- [ ] AC1 The reference's copy with a native clipboard, inside tmux, with neither, and through SSH is recorded as fixtures: the notice, the OSC 52 bytes and the name of the temporary file, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given no native clipboard and no tmux, when a copy runs, then the text leaves as an OSC 52 sequence, is written to the temporary file, and the notice names OSC 52 and the file. Verify: a test at the pseudo-console seam (AS2) compares the bytes and the notice with the fixture.
- [ ] AC3 Given a native clipboard, when a copy runs, then the clipboard holds the text, read back through a synthetic clipboard that is restored after the check, and the notice names the native clipboard. Verify: a test at AS2 compares the notice with the fixture and the clipboard's content.
- [ ] AC4 Given a copy inside tmux, when it runs, then the tmux buffer is loaded with the text, the OSC 52 sequence is wrapped for tmux (or for screen) as the fixture shows, and the notice names the tmux buffer. Verify: a test at AS2 with tmux simulated through the environment compares the bytes, the wrapping and the notice with the fixture.
- [ ] AC5 Given a native clipboard, when a copy runs, then the temporary file is written as well, as the fixture shows, and the notice names it. Verify: a test at AS2 compares the notice with the fixture.
- [ ] AC6 Given the export dialog's clipboard choice, when it copies, then it goes through the same path and shows the same notice. Verify: a test at AS2 on the export dialog.
- [ ] AC7 The ledger row of R3 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal program at AS2 of the root spec on conhost (ADR 0001): the screen, the bytes written to the terminal and a synthetic clipboard. The temporary file is compared through the notice, not on disk (ADR 0015).

## Scope

Owns: clipboard/copy-paths.
Touches shared: the export dialog's clipboard choice (F06, f06/R19), which calls the new path.
Out of scope: the selection copy and `copyOnSelect` (F02, f02/R22), and the Linux clipboard tools (08).

## Open questions

None.
