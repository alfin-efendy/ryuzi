---
id: mods/11
type: story
title: "A mod hears Turns begin and end and adds a line to an answer"
status: ready-for-agent
blocked_by: [09]
covers: [R17]
areas: [mods/turns]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: A mod hears Turns begin and end and adds a line to an answer

## Outcome

A mod hears when a Turn of the main conversation begins and how it ended, and can set a line under the answer. Demo path: run a mod that answers `turn.complete` with `took 3 s`, send a prompt, and read the line under the reply.

## Why

Both published mods keep their panes current from these two events. Spec: mods R17 (`turn.start`, `turn.complete`), and "Events".

## Interfaces

Consumes (exists at this ticket's base):
- the chain of hooks, in which `next(e)` runs what is beneath (from 08)
- the skipping of a hook that fails, and its `.catch` handler (from 09)
Produces (exact, because 12, 22 and 43 build on it):
- the events `turn.start` and `turn.complete` of the main conversation, with one `turnId` for both

## Acceptance criteria

- [ ] AC1 Given a prompt, then `turn.start` arrives after `prompt.submit` and the UserPromptSubmit commands and before the first request, with the text and a `turnId`. The request waits until its hooks have ended. Verify: a test at AS3 with a hook that waits for a file.
- [ ] AC2 Given a Turn that is answered, stopped by the user, refused by the Provider or ended by an error, then `turn.complete` arrives once with the same `turnId`, `reason` is `answer`, `aborted`, `refusal` or `error`, and `answer`, `durationMs`, `isAborted` and `usage` are those of the Turn. Verify: a test at AS3 for each of the four.
- [ ] AC3 Given `refusal`, then `refusal.category` and `refusal.explanation` hold what the Provider said, or `null`. Verify: a test at AS3.
- [ ] AC4 Given a hook that answers another `text` than the answer, then the shell shows it in a line under the answer that names the plugin, and the Model never reads it. A text that equals the answer, or an empty one, adds nothing. Verify: a test at AS2 and one at AS3 that reads the next request.
- [ ] AC5 Given the reference build 2.1.358 with such a mod in a print run, then a fixture holds its output in the three formats, and Ryuzi's output equals it with the names replaced. Verify: a test at AS1 that compares the fixture, and the pull request names the recording steps.
- [ ] AC6 Given a Turn that starts without a typed prompt, such as one after a background task ended, then both events arrive, and `text` is what the contract says for it. Verify: a test at AS5.

## Test seam

AS3 of the root spec for the order and the ends of a Turn, AS2 for the line, AS1 for a print run, and AS5 for the mods.

## Edge cases to pin

- A Turn with several requests to the Model has one pair of events.
- Two mods that each change the text: the outermost one's answer is shown.
- A prompt that a mod dropped has neither event.

## Scope

Owns: mods/turns.
Touches shared: the driver of a Turn, the transcript, the table of names and the coverage list.
Out of scope: the runs of agents (12).

## Open questions

None.
