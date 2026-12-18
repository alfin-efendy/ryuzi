---
id: f07-context-and-memory/23
type: story
title: "/compact reports too little conversation and a failed summary as recorded"
status: ready-for-agent
blocked_by: []
covers: [R36]
areas: [compaction/messages]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: /compact reports too little conversation and a failed summary as recorded

## Outcome

`/compact` with too little conversation, or a failed summary, reports the recorded message and leaves the history intact, and the compaction switch disables the command. Demo path: run `/compact` in a new Session and read the message.

## Why

The reference's messages are not recorded, and Ryuzi reads no compaction switch. Spec: f07-context-and-memory R36.

## Interfaces

Consumes (exists at this ticket's base):
- The `/compact` command and its summary request, which keep the history intact when the summary is incomplete (existing, R35).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md` and `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when these cases run, then the screen rows and the requests are recorded in a new fixture. The cases are, interactive at 120x40, `/compact` in a new Session, `/compact` after one finished Turn, and `/compact` after two Turns whose summary request the mock answers with an HTTP error that the reference does not retry. The same three run in print mode with `-p "/compact"`. Then `/compact` runs in both modes with `DISABLE_COMPACT` set to `1`. Verify: the new fixture tests/fixtures/context/compact-messages-120x40.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then each message equals the recording character for character, and the history sent in the next request is the history before the command. Verify: a test at the shell seam compares the fixture, and one at the executable seam compares the print cases.
- [ ] AC3 Given `DISABLE_COMPACT` set to `1`, when `/compact` runs, then the command is disabled as recorded in both modes. Verify: the same tests.
- [ ] AC4 The ledger row of R36 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent, and the executable at AS1 for print mode. The messages are texts that the reference shows on the screen or writes to stdout, not prose sent to the Provider, so ADR 0025 does not apply to them and the comparison is exact. Only a product name in one of them would change, by ADR 0003. The existing tests of the area stay as guards.

## Edge cases to pin

- The two messages are `Not enough messages to compact.` and the text that follows `Error during compaction: ` (static reading, chunk-apeq4vjx.js and chunk-ctb1vsm8.js). The recording gives the whole screen text around them.
- `DISABLE_COMPACT` has no `CLAUDE_` prefix, so Ryuzi reads it under that name (ADR 0004). Whether it also stops automatic compaction is recorded by 24, not here.

## Scope

Owns: compaction/messages.
Touches shared: none.
Out of scope: automatic compaction (24), and the `/context` line that reads `Compaction is off.` (R34, delivered).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/terminal_compaction.rs`. In an earlier measurement of the reference (`D:/ryuzi-probes/orchestrator/stock/n112/RESULT.md`, case `ac2-summary-fails`), a summary request answered with HTTP 500 was retried up to 10 times with a growing delay, so a quick failure needs a status the reference does not retry. The case names the status it used. The harness's `b2.status(code, object)` scripts such a reply. The harness cannot run a shell, which these cases do not need.

## Open questions

None.
