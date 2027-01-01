---
id: f05-turns-and-streaming/13
type: story
title: "Esc during a running tool ends it and tells the Model that it had started"
status: ready-for-agent
blocked_by: []
covers: [R19]
areas: [turn/esc-tool]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: Esc during a running tool ends it and tells the Model that it had started

## Outcome

A command, an edit or a tool server's call that Esc or a new message cuts off after it started is told to the Model as stopped while running, so that the Model checks before it does the work again. Demo path: let the Model run a command that writes a file and then sleeps, press Esc, send `Go on.`, and read the call's result in the next request.

## Why

Ryuzi tells a started call as refused: `The user doesn't want to proceed with this tool use. The tool use was rejected (eg. if it was a file edit, the new_string was NOT written to the file). …` (`REJECTED` in `crates/ryuzi-engine/src/application/tools/specs.rs`), as 2.1.337 did and `tests/fixtures/terminal/esc-during-tool-call-120x40.json` records. That is false for a call that had started, and can make the Model do the work twice. The reference fixed it in 2.1.352 (changelog 2.1.352, for Esc after a command or an edit started, and for a tool server's action that a new message cut off). Spec: f05-turns-and-streaming R19.

The strings of 2.1.358 hold the new text. It follows the old one: `Correction to the text above: this call was stopped while running, not refused before it ran. It may have run in part or in full, and its changes may have been written. No permission prompt was involved. Work it started elsewhere (a remote command, a background process) may still be running, so check before starting the same work again. The instruction to stop and wait still stands.`

`tests/fixtures/terminal/interrupt-resistant-shell-120x40.json` is compared by no test. It records Esc after such a command has ended. Esc over a command that still runs and ignores termination is not recorded.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/terminal/interrupt-resistant-shell-120x40.json`, when the prompt `SHELL_INTERRUPT_INPUT` makes the Model call `Bash` with the command `trap '' TERM INT; printf 'SHELL_STARTED\n' > shell-started.txt; sleep 8; printf 'SHELL_SURVIVED\n' > shell-ended.txt`, the description `SHELL_WORK` and the timeout 12000 under an allow rule for `Bash`, then the call shows `SHELL_WORK` with its elapsed seconds while it runs, ends on its own, the working folder holds `shell-started.txt` with `SHELL_STARTED` and `shell-ended.txt` with `SHELL_SURVIVED` (each line ends with LF), and `● SHELL_NEXT_REPLY` with the completion row follows. Verify: a test at the interactive seam runs the command in a real shell and compares the fixture's frames.
- [ ] AC2 Given the same fixture, when Esc is pressed after `SHELL_NEXT_REPLY` is on screen, then no row changes and no request is sent. Then `SHELL_NEXT` sent gets the third main request, whose history holds the tool use, its successful result `(Bash completed with no output)` (31 characters, `is_error` false), `SHELL_NEXT_REPLY` and `SHELL_NEXT`, and holds no interruption marker. Verify: the same test asserts the three main requests the mock Provider received.
- [ ] AC3 The reference's results for calls that are cut off are recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, at 120x40, each with the request that follows: Esc over a running `Bash` command, over the same command that ignores `TERM` and `INT`, over a running call of a loopback tool server, and over a call whose permission question is open; a reply of two calls with Esc during the first; and a new message sent at once (`ctrl+x ctrl+s`) during the tool server's call. Two print cases end a `Bash` command and a tool server's call with Ctrl+C. The cases with a shell run outside the sandbox. Verify: manual: the new fixture tests/fixtures/terminal/esc-started-call-120x40.json exists, names the reference build, holds which processes were left, and `make docs-check` accepts it.
- [ ] AC4 Given a call that had started, when Esc, Ctrl+C in print mode or a message sent at once cuts it off, then its result has the recorded text, with Ryuzi's name where the reference names itself (ADR 0025), and `is_error` as recorded. Given a call that had not started (an open question, or a later call of the reply), then it keeps the text of a call that did not run. Verify: a test at the interactive seam and one at the executable seam compare each case.
- [ ] AC5 Given the command that ignores termination, when Esc is pressed while it runs, then its process tree has ended after the time the recording shows, `shell-ended.txt` is written or not as recorded, and the shell takes the next prompt. Verify: the same test in a real shell looks for the processes it started.
- [ ] AC6 Given an edit or a write that was on the disk when the interrupt came, then its result is the one of the finished call, and the file and the history agree. Verify: a test that interrupts between the write and the result.
- [ ] AC7 The ledger row of R19 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. The notes of the older fixtures that hold the old text stay as they are, and the tests that compare them name this ticket. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`. The print cases are observed at AS1.

Rows are compared as the fixture's `normalizations` say: the seconds counters, the spinner verb and `{clock}` by their form. The footer's mode label is not compared (the reference starts in auto mode and Ryuzi in `default`, ADR 0025). Requests are compared by model, stream flag, message roles and order, and the functional text (the prompt, the tool use and the tool result). The system prompt, the reminder and the environment text are Ryuzi's own wording (ADR 0025), so a test checks where they stand and not their characters. Title requests are F06's and are not compared.

## Edge cases to pin

- The command of AC1 runs about 8 s while the timeout is 12 s, so the test waits for the end of the command before the Esc.
- WebFetch and web search are cut off as any other call that had started.

## Scope

Owns: turn/esc-tool.
Touches shared: the result texts of the tools (`crates/ryuzi-engine/src/application/tools/specs.rs`) and every place that gives a cut call its result, print mode's too (11 compares the records there).
Out of scope: the tool's own permission and result display (F08), and the result of a sub-agent that is stopped (F12), which takes the same rule with its own words.

## Hints (may be stale)

The existing test is `apps/cli/src/adapters/input/tui/tests.rs::esc_during_a_running_call_ends_it_and_records_no_result`, which compares `tests/fixtures/terminal/esc-during-tool-call-120x40.json`. The reading of a Session back compares a result with the constant (`apps/cli/src/adapters/input/tui/conversation/replay.rs`), so journals with the older text must still be drawn as interrupted.

## Open questions

None.
