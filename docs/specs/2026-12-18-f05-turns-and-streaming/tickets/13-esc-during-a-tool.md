---
id: f05-turns-and-streaming/13
type: story
title: "Esc during a running tool matches its fixture"
status: ready-for-agent
blocked_by: []
covers: [R19]
areas: [turn/esc-tool]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: Esc during a running tool matches its fixture

## Outcome

A shell command that traps `TERM` and `INT` runs to its end under the Bash tool, its result goes to the Model, and an Esc pressed after the reply is on screen changes nothing, as `tests/fixtures/terminal/interrupt-resistant-shell-120x40.json` records. Demo path: run the new terminal test and see the recorded frames pass.

## Why

The fixture is compared by no test. Spec: f05-turns-and-streaming R19. The fixture records Esc after such a command has ended. Esc over a command that is still running and ignores termination is not recorded (register part of this family, the interrupt during a tool call row, and its own row for this fixture).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/terminal/interrupt-resistant-shell-120x40.json`, when the prompt `SHELL_INTERRUPT_INPUT` makes the Model call `Bash` with the command `trap '' TERM INT; printf 'SHELL_STARTED\n' > shell-started.txt; sleep 8; printf 'SHELL_SURVIVED\n' > shell-ended.txt`, the description `SHELL_WORK` and the timeout 12000 under an allow rule for `Bash`, then the call shows `SHELL_WORK` with its elapsed seconds while it runs, ends on its own, the working folder holds `shell-started.txt` with `SHELL_STARTED` and `shell-ended.txt` with `SHELL_SURVIVED` (each line ends with LF), and `● SHELL_NEXT_REPLY` with the completion row follows. Verify: a test at the interactive seam runs the command in a real shell and compares the fixture's frames.
- [ ] AC2 Given the same fixture, when Esc is pressed after `SHELL_NEXT_REPLY` is on screen, then no row changes and no request is sent. Then `SHELL_NEXT` sent gets the third main request, whose history holds the tool use, its successful result `(Bash completed with no output)` (31 characters, `is_error` false), `SHELL_NEXT_REPLY` and `SHELL_NEXT`, and holds no interruption marker. Verify: the same test asserts the three main requests the mock Provider received.
- [ ] AC3 The ledger row of R19 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

Rows are compared as the fixture's `normalizations` say: the seconds counters, the spinner verb and `{clock}` by their form. The footer's mode label is not compared (the reference starts in auto mode and Ryuzi in `default`, ADR 0025). Requests are compared by model, stream flag, message roles and order, and the functional text (the prompt, the tool use and the tool result). The system prompt, the reminder and the environment text are Ryuzi's own wording (ADR 0025), so a test checks where they stand and not their characters. Title requests are F06's and are not compared.

## Edge cases to pin

- The command runs about 8 s while the timeout is 12 s, so the test waits for the end of the command before the Esc.

## Scope

Owns: turn/esc-tool.
Touches shared: none.
Out of scope: Esc over a command that is still running and ignores termination (not recorded, since the harness cannot start a shell inside its sandbox), and the tool's own permission and result display (F08). Esc over a running tool that stops at once is proven by the existing test.

## Hints (may be stale)

The existing test is `apps/cli/src/adapters/input/tui/tests.rs::esc_during_a_running_call_ends_it_and_records_no_result`, which compares `tests/fixtures/terminal/esc-during-tool-call-120x40.json`.

## Open questions

None.
