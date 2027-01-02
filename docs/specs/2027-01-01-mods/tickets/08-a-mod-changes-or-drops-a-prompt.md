---
id: mods/08
type: story
title: "A mod changes or drops a prompt before it becomes a Turn"
status: ready-for-agent
blocked_by: [05]
covers: [R12, R17]
areas: [mods/chain]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: A mod changes or drops a prompt before it becomes a Turn

## Outcome

A mod that hooks `prompt.submit` reads each prompt before it becomes a Turn, and can change its text, add context for the Model or drop it with a reason. Demo path: run a mod that adds `Answer in one line.` as context, send a prompt, and read the request at the mock Provider.

## Why

The first event that changes something. It brings the chain that every other event uses. Spec: mods R12, R17 (`prompt.submit`), "The chain and the commands".

## Interfaces

Consumes (exists at this ticket's base):
- the port for mods, with its four operations (from 01)
- the mods of a shell Session, loaded after the first screen, with `surface: 'terminal'` and `isInteractive: true` (from 05)
- The UserPromptSubmit commands, and what the shell and a print run show when one of them blocks a prompt (existing).
Produces (exact, because every event builds on it):
- the chain of hooks, in which `next(e)` runs what is beneath and resolves to its answer. Hooks nest in the order in which plugins load, and within one mod in the order in which they were added, the first outermost
- the matcher of `on`, with its limits of 8 levels, 256 values and 64 KiB for one text
- `next.event` and `next.origin`, which is `{ plugin: 'engine', tier: 'core' }` for Ryuzi
- the event `prompt.submit` with its `origin`

## Acceptance criteria

- [ ] AC1 Given two plugins that each hook `prompt.submit` and log before and after `next(e)`, then the order is first, second, second, first, and the UserPromptSubmit commands ran between the two halves. Verify: a test at AS5 with a command that leaves a mark.
- [ ] AC2 Given a hook that passes `{ ...e, text: 'B' }` for the prompt `A`, then the hook beneath, the commands, the Model and the transcript have `B`. Verify: a test at AS3 that reads the request, and one at AS2 that reads the screen.
- [ ] AC3 Given a hook that adds two entries to `context`, then the Model gets both with the prompt and the transcript does not show them. Verify: a test at AS3 that reads the request.
- [ ] AC4 Given a hook that answers `{ drop: 'not now' }`, then no request leaves, and the user sees the reason. In a print run the reason stands where the recording of AC7 has it, and the exit status is the recorded one. The words are those that Ryuzi has for a prompt that a UserPromptSubmit command blocks. Verify: a test at AS2 and one at AS1 for each output format.
- [ ] AC5 Given a matcher with a text, a RegExp, a list and a nested object, then only the prompts that match reach the hook. A matcher over one of its limits makes `on` throw. Verify: a test at the chain's interface.
- [ ] AC6 Given prompts from the shell's prompt, from `-p`, from a background task's end, from a schedule and from a peer, then `e.origin.kind` is `composer`, `sdk`, `task-notification`, `scheduled-trigger` and `peer`. Given a prompt that is typed while a Turn runs, then `e.turnId` is that Turn's and `e.wait` says whether it waits for its end. Verify: a test at AS5 for each that Ryuzi raises today.
- [ ] AC7 Given the reference build 2.1.358 with a mod that drops a prompt, one that changes it and one that adds context, then a fixture holds the output of `-p` in its three formats, the exit status and the requests. Verify: the fixture exists, and the pull request names the recording steps and the build.

## Test seam

AS5 of the root spec for the events, AS3 for what the Model gets, AS1 and AS2 for what the user sees. The chain's own interface for the order and the matcher.

## Edge cases to pin

- A hook that changes `origin` or `turnId` of `e` passes a wrong shape, which 09 skips. Until then the change is ignored.
- A hook that answers without `next` while the prompt holds an image: the image goes with the prompt, or is dropped with it.
- A slash command that becomes a prompt for the Model has `command` filled.
- No lock of the commands' run is held while a mod runs.

## Scope

Owns: mods/chain.
Touches shared: the submit path of the shell and of a print run, the table of names and the coverage list.
Out of scope: a hook that fails (09), and `$.prompt.submit` (22).

## Hints (may be stale)

- `SessionHooks::prompt_submit` and `TurnHooks::submit` in `crates/ryuzi-engine/src/application/driver.rs`. Both hold one lock for a whole run of hooks.

## Open questions

None.
