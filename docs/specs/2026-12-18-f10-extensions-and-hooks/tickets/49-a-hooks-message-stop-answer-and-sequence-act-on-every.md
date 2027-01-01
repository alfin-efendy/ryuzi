---
id: f10-extensions-and-hooks/49
type: story
title: "A hook's message, stop answer and terminal sequence act on every event"
status: ready-for-agent
blocked_by: []
covers: [R3]
areas: [hooks/common-answer]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 49: A hook's message, stop answer and terminal sequence act on every event

## Outcome

The keys that every hook may answer with act the same on each event: `systemMessage` is shown, `continue` false ends the Turn with its `stopReason`, and `terminalSequence` rings or notifies. Demo path: print a turn with a PostToolUse hook that returns `{"systemMessage":"CHECKED"}` and read the message.

## Why

Ryuzi shows `systemMessage` for PreToolUse and Stop only, and acts on `continue` false for Stop only. An answer that names another event, or JSON of a wrong shape, is dropped without a word. `terminalSequence` is read nowhere. Spec: f10-extensions-and-hooks R3.

Static reading of the reference, which the recording confirms or corrects:

- `terminalSequence` is a sequence that the program writes for the hook: "Only notification/title OSCs (0, 1, 2, 9, 99, 777) and BEL are permitted; anything else is dropped." (chunk-56csbrsp.js)
- `decision` `approve` is the old form of `permissionDecision` `allow` (chunk-apeq4vjx.js, `LTn`).
- Output that looks like JSON and does not fit gives the notice `<hook> hook output invalid: <reason>` (chunk-apeq4vjx.js, `xTn`).

## Interfaces

Consumes (exists at this ticket's base):
- The reading of a command hook's JSON answer for PreToolUse, PostToolUse, PostToolUseFailure, SessionStart, UserPromptSubmit and Stop, and the notices a hook can give in print mode and in the shell (existing).
Produces:
- Nothing that another ticket builds on. The hook types of 56 and 57 and the events of the other hook tickets read their answers through the same code, whichever lands first.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode and in the shell, when a command hook of each of SessionStart, PreToolUse, PostToolUse, PostToolUseFailure and Stop answers with one of these, then the screen rows, the stream records, the next request, the result and the exit status are recorded: `systemMessage`; `continue` false with and without `stopReason`; on PreToolUse `{"decision":"approve"}` for a call without a rule; an answer whose `hookEventName` is another event's; an object with a key of the wrong type; text that starts with `{` and is no JSON; and `terminalSequence` with OSC 0, OSC 9, OSC 777, BEL and a cursor movement. The hooks start a shell, so the runs are made outside the harness's sandbox, as that file says. Verify: the new fixtures tests/fixtures/extensions/hook-common-answers-print.json and tests/fixtures/extensions/hook-common-answers-120x40.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given a hook of any of the five events that answers with `systemMessage`, then the shell shows the text in the recorded row and print mode writes it where the fixture has it. Verify: a test at AS1 and one at AS2 for each event compare the fixtures.
- [ ] AC3 Given a hook of any of the five events that answers with `continue` false, then the Turn ends where the fixture ends it, with the `stopReason` in the recorded place, and no further request is sent. Verify: a test at AS1 for each event counts the requests and compares the result and the exit status.
- [ ] AC4 Given `{"decision":"approve"}` from a PreToolUse hook, then the call runs as with `permissionDecision` `allow`, and a deny rule still refuses it. Verify: a test at AS1 compares both cases.
- [ ] AC5 Given an answer for another event, an object that does not fit, or broken JSON, then the notice of the fixture is shown, the answer has no effect and the Turn goes on. Verify: a test at AS1 for each case compares the fixture.
- [ ] AC6 Given `terminalSequence`, then the shell writes the sequences that the fixture shows written, and writes none of the others. Print mode acts as recorded. Verify: a test at AS2 reads the bytes that the terminal received for each of the five sequences.
- [ ] AC7 The ledger row of R3 cites the new fixtures and tests and loses `systemMessage`, `continue`, `stopReason` and `terminalSequence` from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec for print runs, observed through stdout, stderr, the records, the requests and the exit status. AS2 on conhost for the rows and the bytes of the shell.

Short texts are compared as recorded with the product's name replaced (ADR 0003, ADR 0046).

## Edge cases to pin

- Two hooks of one event that both answer with `systemMessage`: both are shown, in the recorded order.
- A sequence is written only when the hook ran: an untrusted workspace's hooks run nothing in print mode (ADR 0052).
- An answer whose `terminalSequence` is dropped still has its other keys read.

## Scope

Owns: hooks/common-answer.
Touches shared: the reading of a hook's answer in `crates/ryuzi-engine/src/adapters/output/hooks.rs`.
Out of scope: `suppressOutput` and the members of UserPromptSubmit and SessionStart (04), the block decisions of PostToolUse (51), and the members that belong to one event (05 to 13).

## Hints (may be stale)

`answer` shows a system message and is called by `tool_answer` and `stop_answer` only. `context` and `post_note` read `hookSpecificOutput` alone.

## Open questions

None.
