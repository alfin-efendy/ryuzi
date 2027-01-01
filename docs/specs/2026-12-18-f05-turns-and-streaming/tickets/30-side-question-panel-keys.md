---
id: f05-turns-and-streaming/30
type: story
title: "The side question panel copies, forks, clears and browses"
status: ready-for-agent
blocked_by: [15]
covers: [R21]
areas: [turn/btw-panel]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: The side question panel copies, forks, clears and browses

## Outcome

In the panel of `/btw`, `c` copies the answer, `f` goes on with the question in a fork, `x` clears the earlier side questions and the arrows browse them. Demo path: ask two side questions, press `⇧←` to see the first answer, and `c` to copy it.

## Why

The recording of the panel shows these keys in its hint row, and 15 draws the question, the answer and Esc only. Spec: f05-turns-and-streaming R21.

Static reading of 2.1.337, which the recording confirms or corrects (`chunk-pxqmbdp6.js`): `c` copies the shown answer, `x` removes the answers of this Session from the panel, `[` and `]` and the shifted arrows step through them, Enter, Space and Esc close the panel, and `f` starts a background fork that takes the side question and its answer along and answers with a row `forked <name> (<id>)`. In 2.1.337 the fork asked the question a second time. 2.1.346 fixed that (changelog 2.1.346).

## Interfaces

Consumes (exists at this ticket's base):
- The panel of a side question with its question, its answer and Esc (from 15)
- The copy to the clipboard (existing, f02) and the start of a fork as a background sub-agent (existing, F12).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's panel is recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, at 120x40, with two side questions answered: each key above on the newest and on the older answer, `f` before the first prompt of a Session, and `f` after one. The fixture holds the rows, the text given to the clipboard, and the requests that follow `f`. Verify: manual: the new fixture tests/fixtures/terminal/btw-panel-keys-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given two answers, when the arrows are pressed, then the panel shows the other question and its answer, and the hint row equals the recording. Verify: a test at the interactive seam compares the fixture.
- [ ] AC3 Given an answer, when `c` is pressed, then the clipboard holds the recorded text and the row says so. Verify: a test reads what the clipboard writer received.
- [ ] AC4 Given an answer, when `f` is pressed, then a fork starts that holds the conversation, the side question and its answer, the question is sent in no request a second time, and the recorded row stands in the transcript. Given a Session with no prompt yet, then the recorded refusal stands there and nothing starts. Verify: a test at the interactive seam reads every request.
- [ ] AC5 Given `x`, then the earlier answers are gone from the panel, the next `/btw` starts with an empty list, and the Session record is unchanged. Verify: the same test.
- [ ] AC6 The ledger row of R21 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames. Rows are compared as the fixture's `normalizations` say.

## Scope

Owns: turn/btw-panel.
Touches shared: the panel of 15.
Out of scope: the lower-case form of key hints in every dialog (F02), and the fork's own view and end (F12).

## Open questions

None.
