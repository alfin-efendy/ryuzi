---
id: f12-background-and-delegated-work/139
type: story
title: "A resumed Session keeps what it was told of its proactivity"
status: ready-for-agent
blocked_by: []
covers: [R75]
areas: [proactivity/resume]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 139: A resumed Session keeps what it was told of its proactivity

## Outcome

A Session that is resumed with another proactivity level, or without one, keeps the old text in its history and gets a new one after it, and a background Session takes the level too. Demo path: start with `--proactivity proactive`, leave, resume with `--proactivity ask` and compare the request with the recording.

## Why

Ryuzi writes the level's text in the environment message anew on a resume. The reference keeps the old text and appends the new one, or a withdrawal. So the Model's view of the past differs, and the Provider's cache of the prompt is lost. Three more points are read from the source and not recorded: `ask` starts in the default mode as `proactive` starts in accept edits; the level's mode stands over the mode that a reopened Session had saved; and with `CLAUDE_CODE_DISABLE_PROACTIVITY` the level `ask` still sets the mode (chunk-7n4mfxe1.js, chunk-rh5zq3bb.js, chunk-8wnzpmd9.js). `--proactivity` beside `--bg` is refused, where the reference hands it on. Spec: f12-background-and-delegated-work R75.

## Interfaces

Consumes (exists at this ticket's base):
- `--proactivity`, `RYUZI_DISABLE_PROACTIVITY`, the level's text and its mode at a launch (existing), and the `--bg` launch with its job (existing, ADR 0089).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a Session of each level is resumed with the same level, with each other one and with none, in print mode and in the shell, when each level meets a `defaultMode` in the settings, a saved mode of plan and of accept edits, and the variable that turns proactivity off, when `/resume` opens another Session inside a shell that has a level, before and after the mode was changed by hand, and when `--bg` has each level, then the requests, the mode in the footer and the job are recorded. Verify: the new fixtures tests/fixtures/background/proactivity-resume-print.json and tests/fixtures/background/proactivity-resume-120x40.json exist and name 2.1.358.
- [ ] AC2 Given a resume with the same level, then the request's earlier messages are byte for byte those of the last one, and nothing is added. Given another level or none, then they are the same too, and the new text or the withdrawal stands at the recorded place. The words are Ryuzi's own (ADR 0025). Verify: a test compares the requests of both launches.
- [ ] AC3 Given each level with a setting and with a saved mode, then the Session starts in the recorded mode. A level never turns on a mode that Ryuzi does not offer (ADR 0025): where the reference takes auto mode, Ryuzi stays as today. Verify: a test per case reads the footer and a call's decision.
- [ ] AC4 Given `--bg` with a level, before or after it, then the background Session runs at that level, and its job keeps it for a wake, a `respawn` and a restart. An unknown level is refused as recorded. Verify: a test reads the first request and the job.
- [ ] AC5 The ledger row of R75 names the new fixtures and tests as proof, and what this ticket builds or measures leaves the gap. Auto mode stays named as a part of the server and web-app phase (product-parity/D21). Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS3 of the root spec for print mode and AS2 for the shell. The background Session is seen through its job and its requests (AS4).

## Edge cases to pin

- A Session that `/clear` emptied: the level's text stands once.
- A fork of such a Session keeps the text of its parent.

## Scope

Owns: proactivity/resume.
Touches shared: the environment message and its updates (f07-context-and-memory/13) and the `--bg` launch (120).
Out of scope: changing the level during a Session (the action `chat:cycleProactivity`, which has no default key, is f02-terminal-interaction R57's, and `set_proactivity_level` is f11-peer-and-control-protocols/36), auto mode, and attachments that a variable turns off (f07-context-and-memory/16).

## Open questions

None.
