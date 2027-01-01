---
id: f02-terminal-interaction/145
type: story
title: "A recalled prompt and a resumed Session keep their pictures"
status: ready-for-agent
blocked_by: []
covers: [R43, R44]
areas: [images/recall-and-resume]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 145: A recalled prompt and a resumed Session keep their pictures

## Outcome

Up brings back a prompt with its picture, a resumed Session still has the pictures of its prompts, and a question of several choices takes a picture in its Other input. Demo path: paste a picture, send the prompt, press Esc, press Up and send again. The second request holds the picture.

## Why

The changelog of 2.1.348 fixed "`↑` bringing back a stopped prompt without its image". The ledger says that in Ryuzi the prompt history and a resumed Session do not carry a pasted picture, and that the Other input of a several-choice question takes none (chunk-w66j2zem.js, `Ve` passes the paste on). Spec: f02-terminal-interaction R43, R44.

## Interfaces

Consumes (exists at this ticket's base):
- The chips of the draft, the prompt history of a launch and of the profile, and the Session journal (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a prompt with a picture is sent, is stopped, is recalled with Up in the same launch and in the next one, and is taken back from the queue, when its Session is resumed and a further prompt is sent, and when a picture is pasted into the Other input of a several-choice question, then the draft, the chips, the journal's entry for the picture and the requests are recorded. Verify: the new fixture tests/fixtures/terminal/image-recall-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each recall, then the chip comes back with its picture or without it as recorded, and the request that follows holds what the draft shows. Verify: a test at the terminal seam compares the fixture and reads the request.
- [ ] AC3 Given a resumed Session, then the requests carry the pictures as recorded, and the transcript shows their chips. Verify: a test resumes the Session in the shell and in print mode.
- [ ] AC4 Given the several-choice question, then the picture goes with the answer as for a single-choice question. Verify: a test at the terminal seam compares the fixture.
- [ ] AC5 What is kept stands in the files that the recording names, under Ryuzi's profile, and a run without persistence keeps nothing. Verify: a test reads the profile.
- [ ] AC6 The ledger rows of R43 and R44 cite the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference. The clipboard is the stand-in of the existing picture tests.

## Scope

Owns: images/recall-and-resume.
Touches shared: the prompt history and the journal of F06.
Out of scope: which Providers get the picture (144).

## Open questions

None.
