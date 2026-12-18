---
id: f02-terminal-interaction/36
type: story
title: "The screen-reader mode draws flat output"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [terminal/screen-reader]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: The screen-reader mode draws flat output

## Outcome

The screen-reader mode (the `--ax-screen-reader` root option) and the accessibility variables draw screen-reader output (flat text, no decorative borders or animations, the native cursor) and time its announcements. Demo path: Start with `--ax-screen-reader` and read the output: flat text, no borders or animations and the native cursor.

## Why

R40 is unmeasured: nothing records screen-reader output; Ryuzi shows `--ax-screen-reader` in help only. The option is an item of R40 here (spec D13), not of F01. Spec: f02-terminal-interaction R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R40 is recorded as fixtures under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. The cases are: `--ax-screen-reader`; `CLAUDE_AX_SCREEN_READER` set alone; the flag and the variable together; `CLAUDE_CODE_ACCESSIBILITY` and `CLAUDE_CODE_NATIVE_CURSOR` each alone and with the mode on; `CLAUDE_AX_SCREEN_READER_FROM_EDITOR`; and `CLAUDE_AX_STARTUP_QUIET_MS`, `CLAUDE_AX_PREPARK_MS`, `CLAUDE_AX_ANNOUNCEMENT_HOLD_MS` and `CLAUDE_AX_REWRITE_HELD_ANNOUNCEMENT` each set against a reply and a permission prompt. Each case records the rows, the cursor, the raw output with its arrival times, and what is written first at launch. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--ax-screen-reader`, or `RYUZI_AX_SCREEN_READER` set, then the launch, a Turn and a permission prompt draw flat text with no decorative borders or animations, and the cursor is the terminal's own, as AC1's recording shows. Ryuzi accepts the option and no longer lists it only in help. Verify: a test at the AS2 seam compares the rows, the cursor and the raw output of AC1's recordings at 120x40, and at 80x24 after a resize step.
- [ ] AC3 Given `RYUZI_ACCESSIBILITY`, `RYUZI_NATIVE_CURSOR`, `RYUZI_AX_SCREEN_READER_FROM_EDITOR`, `RYUZI_AX_STARTUP_QUIET_MS`, `RYUZI_AX_PREPARK_MS`, `RYUZI_AX_ANNOUNCEMENT_HOLD_MS` or `RYUZI_AX_REWRITE_HELD_ANNOUNCEMENT` (ADR 0004 maps the comparator's `CLAUDE_CODE_` and `CLAUDE_` names to these; Ryuzi never reads the old names), then the announcements are timed and drawn as the recording of that variable shows. Verify: a test at the AS2 seam sets each Ryuzi name and compares the arrival times of the output with the timed rules of `research/register.md`, not as fixed values.
- [ ] AC4 The ledger row of R40 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Accessible output is checked apart from the decorated screen. Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: terminal/screen-reader.
Touches shared: none.
Out of scope: the rows of other tickets of this set; `INK_SCREEN_READER`, whose name in Ryuzi waits for the owner's answer given with this ticket's report; the `axScreenReader` setting, which `research/surface.md` does not list.

## Hints (may be stale)

By static reading of `chunk-74vjqhew.js`, the flag wins over the variable, the startup quiet period defaults to 3000 ms (at most 600000), the pre-park delay to 0 (at most 5000), and the reference prints a line `[Screen Reader Mode: on via <source>]`. Text from the reference that names the product takes ADR 0003's substitution.

## Open questions

None.
