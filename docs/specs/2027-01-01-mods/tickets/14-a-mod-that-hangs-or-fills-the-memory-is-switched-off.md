---
id: mods/14
type: story
title: "A mod that hangs or fills the memory is switched off"
status: ready-for-agent
blocked_by: [09]
covers: [R15]
areas: [mods/switch-off]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: A mod that hangs or fills the memory is switched off

## Outcome

A mod that runs 5 seconds without a pause, or uses more than 128 MiB, is switched off for the Session, and one dim line says so. Demo path: run a mod with an endless loop in a `turn.start` hook, send a prompt, and read the line in the transcript while the Turn goes on.

## Why

Nobody can wait for a loop that never ends, and one mod must not take the others with it. Spec: mods R15, S5 (the two texts).

## Interfaces

Consumes (exists at this ticket's base):
- the QuickJS adapter for mods, with one runtime and one thread for each mod (from 01)
- the skipping of a hook that fails, and its `.catch` handler (from 09)
Produces (exact, because 24, 37 and 43 build on it):
- the end of a mod that Ryuzi switches off. Its hooks are skipped and its commands go, and the shell is told once with the plugin's name and the reason

## Acceptance criteria

- [ ] AC1 Given an endless loop in a hook, then the mod is switched off after 5 seconds, the Turn goes on, and the transcript has the dim line `The mod of <plugin> ran for 5 seconds without a pause, so Ryuzi switched it off for this session. /reload-plugins starts it again.` Verify: a test at AS2 with a shorter bound, and one with the real bound that is run by hand.
- [ ] AC2 Given a mod that fills memory, then it is switched off at 128 MiB, the program runs on, and the line is `The mod of <plugin> used more than 128 MB of memory, so Ryuzi switched it off for this session. /reload-plugins starts it again.` The memory of the program falls again. Verify: a test at AS5 that reads the process's memory before and after.
- [ ] AC3 Given a second mod, then its hooks run while the first loops and after the first is gone. Verify: a test at AS5 with a mod that logs at each Turn.
- [ ] AC4 Given a tool call that waits in a hook of the mod that is switched off, then the call goes on as if the hook were skipped. When the hook had called `next`, that result stands. Verify: a test at AS5 for both.
- [ ] AC5 Given a print run, then the line goes to the debug log, and the run ends with its answer. Verify: a test at AS5.

## Test seam

AS5 of the root spec for the effect on the Session, and AS2 for the line.

## Edge cases to pin

- A loop inside `register`, in a timer and in a `.catch` handler.
- A regular expression that never ends is ended too.
- A mod that catches every error cannot catch this end.

## Scope

Owns: mods/switch-off.
Touches shared: the transcript (one dim line).
Out of scope: starting the mod again (41), and its panes and its band, which go with the same signal in 24 and 37.

## Hints (may be stale)

- The workflow adapter ends a script through the interrupt handler and counts its memory with an allocator of its own.

## Open questions

None.
