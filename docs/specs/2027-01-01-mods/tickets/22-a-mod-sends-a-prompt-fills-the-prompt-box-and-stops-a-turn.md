---
id: mods/22
type: story
title: "A mod sends a prompt, fills the prompt box and stops a Turn"
status: ready-for-agent
blocked_by: [11, 15]
covers: [R20, R21, R24]
areas: [mods/prompt-calls]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: A mod sends a prompt, fills the prompt box and stops a Turn

## Outcome

A mod sends a prompt of its own, writes a draft into the prompt box and stops the running Turn. Demo path: run a mod whose command `/ask` submits `List the open TODOs`, type `/ask`, and see the prompt with the plugin's name in the transcript and the Model's answer to it.

## Why

The buttons of both published mods end in a prompt or a draft. Spec: mods R24, R20 (`prompt`, `turn`), the calls table.

## Interfaces

Consumes (exists at this ticket's base):
- the event `prompt.submit` with its `origin` (from 08)
- the events `turn.start` and `turn.complete` of the main conversation, with one `turnId` for both (from 11)
- the event `command.run` for every slash command, built-in ones included, with its `origin` and `presentation` (from 15)
- The queue of prompts, the prompt box and the interruption of a Turn (existing).
Produces (exact, because 34, 43 and 45 build on it):
- `$.prompt.submit`, `$.prompt.fill` and `$.turn.abort`

## Acceptance criteria

- [ ] AC1 Given `$.prompt.submit({ text })` while the Session is idle, then a Turn starts with it. While a Turn runs, the prompt waits for its end. With `wait: false` it enters the running Turn after the tool calls that are under way. Verify: a test at AS3 for the three.
- [ ] AC2 Given a prompt of a mod, then the transcript names the plugin, and the Model reads before the text one line in Ryuzi's words that names it. With `asUser: true` the Model reads the text alone. `@file` in the text is not expanded in either case. Verify: a test at AS3 that reads the request and one at AS2 for the transcript.
- [ ] AC3 Given a call from a `session.start` hook or a timer, then the promise answers when the prompt enters its Turn, with what the `prompt.submit` hooks made of it. From a hook that a command or a Turn waits for, it answers as soon as the prompt is queued. Verify: a test at AS5 for both, in which the second ends within 2 seconds.
- [ ] AC4 Given a mod that hooks `prompt.submit` and sends one from that hook, then the hook does not hear its own prompt, and the hooks of another mod do, with `origin.kind` `plugin` and the sender's name. Verify: a test at AS5 with two mods.
- [ ] AC5 Given a print run, then it ends only after a waiting prompt of a mod has had its Turn, and `--max-turns` and Ctrl+C end it before that. Verify: a test at AS1 for the three.
- [ ] AC6 Given `$.prompt.fill` with `replace`, `append`, `insert` and a `cursor`, then the prompt box holds the text and the caret stands there, and the answer is `{ isFilled: true, text, cursor }`. In a print run it is `isFilled: false` with `no_composer`, and with an open dialog `dialog`, and the draft is unchanged. Verify: a test at AS2 and one at AS5.
- [ ] AC7 Given `$.turn.abort({ turnId })` of the running Turn, then the Turn and its tools stop, `turn.complete` arrives with `aborted`, and the transcript has no line about an interruption by the user. Given another id, then the call rejects and names both ids. Verify: a test at AS3 and one at AS2.

## Test seam

AS3 of the root spec for the requests, AS2 for the prompt box and the transcript, AS1 and AS5 for a print run.

## Edge cases to pin

- A mod that is switched off while its prompt waits: the prompt is still sent, because R15 does not name it among the things that go.
- A prompt of a mod is listed in the rewind like a typed one when it has `asUser`.
- `consent` and `decorations` are taken and change nothing.
- `fill` keeps characters that a terminal draws as nothing out of the draft.

## Scope

Owns: mods/prompt-calls.
Touches shared: the queue of prompts, the prompt box and the end of a print run.
Out of scope: `$.prompt.read`, `paint` and `suggest`, which are missing parts.

## Open questions

None.
