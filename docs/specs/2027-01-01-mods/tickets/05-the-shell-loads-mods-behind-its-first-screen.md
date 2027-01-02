---
id: mods/05
type: story
title: "The shell loads mods behind its first screen"
status: ready-for-agent
blocked_by: [04]
covers: [R1, R5]
areas: [mods/shell-start]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: The shell loads mods behind its first screen

## Outcome

The shell shows its first screen at once and loads the mods behind it. The first prompt waits until they are ready, at most 10 seconds. Demo path: start the shell with a mod whose `register` takes 3 seconds, type a prompt at once and press Enter. The letters appear at once, and the request leaves after the mod is ready.

## Why

A mod must hear the first prompt, and it must not hold the screen. Spec: mods R1, R5.

## Interfaces

Consumes (exists at this ticket's base):
- the port for mods, with its four operations (from 01)
- the event `session.start` and the members `$.plugin`, `$.ui.log` (from 01)
- the reasons of a load failure, each with the file and the line where there is one (from 04)
- The queue that holds a prompt of the shell while the tool servers start (existing).
Produces (exact, because every ticket with a screen builds on it):
- the mods of a shell Session, loaded after the first screen, with `surface: 'terminal'` and `isInteractive: true`
- the gate that holds the first prompt until every mod is ready or failed

## Acceptance criteria

- [ ] AC1 Given a mod whose `register` takes 3 seconds, when the shell starts, then the first screen and a typed letter appear before the mod is ready. Verify: a test at AS2 with a module that waits for a file which the test writes.
- [ ] AC2 Given the same mod and a prompt that is sent at once, then the request reaches the Provider after `register` and the `session.start` hooks have ended. Verify: a test at AS2 that compares the order of the mod's file and the recorded request.
- [ ] AC3 Given a mod that has not loaded after 10 seconds, then the prompt goes, the mod counts as failed with the reason that loading took longer than 10 seconds, and it hears nothing later. A `session.start` hook that still runs at that moment goes on beside the Turn. Verify: a test in the default lane with a shorter bound, in the shell and in a print run.
- [ ] AC4 Given a shell Session, then `session.start` arrives once with `surface: 'terminal'` and `isInteractive: true`, and not again at `/clear`, at a resume inside the shell or after a compaction. Verify: a test at AS2 that counts the mod's marks.
- [ ] AC5 Given a shell whose plugins have no mod, then it starts no engine and no thread for mods, and its first prompt waits for nothing new. Verify: a test in the shell's own seam that counts the engines started.

## Test seam

AS2 of the root spec: the shell on conhost with a plugin folder. The shell's own in-process seam for AC5.

## Edge cases to pin

- The user leaves the shell while a mod is still loading: the program ends without a wait.
- A background Session is a shell in a pseudo console, so it loads its mods in the same way.
- The user clears the prompt while it waits: nothing is sent when the mods are ready.

## Scope

Owns: mods/shell-start.
Touches shared: the start of the shell and the queue of the first prompt.
Out of scope: everything that a mod draws (24 and later), and `$.ui.log` in the transcript (39), which goes to the debug log until then.

## Hints (may be stale)

- `Shell::can_send` and `drain_queue` in `apps/cli/src/adapters/input/tui/shell.rs`, and `waits_for_inventory` of the tool servers.
- SessionStart commands run on the shell's own thread today. A mod must not.

## Open questions

None.
