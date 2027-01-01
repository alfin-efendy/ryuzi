---
id: f02-terminal-interaction/151
type: story
title: "Ctrl+C or Ctrl+D pressed twice leaves every prompt and form"
status: ready-for-agent
blocked_by: []
covers: [R59, R65]
areas: [dialogs/double-interrupt]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 151: Ctrl+C or Ctrl+D pressed twice leaves every prompt and form

## Outcome

At a permission prompt, a question, a plan, a tool server's form and the start-up questions, Ctrl+C or Ctrl+D pressed twice cancels or exits. Demo path: let the Model ask to run a command and press Ctrl+D twice. The prompt is gone and nothing ran.

## Why

The changelog of 2.1.339 says "Fixed Ctrl+C and Ctrl+D doing nothing at permission prompts, in MCP server forms and in `claude setup-token`: pressed twice, they now cancel or exit", and 2.1.340 the same for "some prompts". In Ryuzi neither key does anything at an open permission, question or plan prompt, as 2.1.337 was recorded (`prompt_owns_interrupt`, and the test `question_ctrl_c`). Spec: f02-terminal-interaction R59, R65.

## Interfaces

Consumes (exists at this ticket's base):
- The pair windows of Ctrl+C and Ctrl+D with their hints (`cancellation.rs`, existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when Ctrl+C and Ctrl+D are pressed once, twice within the window and twice outside it at a Bash prompt, an Edit prompt, a question with its Other input open and closed, its review page, a plan, a tool server's form, the trust question and the first-run screens, then the screen, the hint, the tool result, the requests and the exit status are recorded. Verify: the new fixture tests/fixtures/terminal/double-interrupt-at-prompts-120x40.json exists, names the reference build, and `make docs-check` accepts it. The form is a case once Ryuzi has one (f11-peer-and-control-protocols/13).
- [ ] AC2 Given each prompt that Ryuzi has, then the first and the second press do what is recorded, with the recorded hint. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given two presses at a prompt, then no Action runs, the Model gets the recorded result or none, and a background command stays as recorded. Verify: the same test reads the mock's log and the workspace.
- [ ] AC4 Given a prompt of a sub-agent and one of a background Session that is attached, then the presses act on that prompt. Verify: a test for each.
- [ ] AC5 Given one press and then another key, then the prompt takes the key as before. Verify: the existing tests of the prompts' keys pass.
- [ ] AC6 The ledger rows of R59 and R65 cite the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: dialogs/double-interrupt.
Touches shared: the permission prompts of F08, whose answers do not change.
Out of scope: text typed or pasted at a prompt (F08), the field that Ctrl+C clears in screen-reader mode (156), and `setup-token` (F04).

## Open questions

None.
