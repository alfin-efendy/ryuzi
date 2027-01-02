---
id: f08-actions-and-tools/45
type: story
title: "The shell asks once before REPL mode comes on, and shows what a script does"
status: cancelled
blocked_by: [23]
covers: []
areas: [tools/repl-shell]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 45: The shell asks once before REPL mode comes on, and shows what a script does

## Outcome

Cancelled on 2027-01-02: the probe of 23 showed that 2.1.358 does not turn REPL mode on in the harness (tests/fixtures/authorization/repl-mode-probe-print.json), and [ADR 0107](../../../adr/0107-turn-on-repl-mode-without-the-refusals-that-name-the-vendor.md) builds nothing in that case. 23 holds R53. The number 45 stays with this file. The rest of this file is the text before the cancellation.

A person who sets `RYUZI_EXPERIMENTAL_CODE_MODE=1` and starts the shell is asked once whether to turn REPL mode on, and reads what it changes. In the mode, the transcript shows the script's calls, and a question about one of them stays open until it is answered. Demo path: set the variable, start `ryuzi`, answer Yes, start it again and see no question.

## Why

23 gives the mode to a print run, which is not asked. The shell has its own way in, and a conversation that was begun in the mode has to go on without it. Spec: f08-actions-and-tools R53.

- The question (`chunk-zxqfen67.js`): the title `Code Mode (experimental)`, four paragraphs, `Yes, turn on Code Mode` and `No, start without it`, with the focus on No and Escape as No. A Yes is saved as `codeModeCaveatsAcceptedV1` and `codeModeAutoModeCaveatAcceptedV1` in the global state file (`chunk-q8h9wc1w.js`). When it cannot be saved, the mode stays off (`unsaved`).
- The sources (`chunk-q8h9wc1w.js`): in the shell the variable counts from the environment, from the user's settings and from `--settings`. A project's or a local file cannot turn the mode on, and any source can keep it off.
- 2.1.340: questions and permission prompts of a script no longer close before the user can answer, and the user's messages are not held back while a background agent is busy.
- 2.1.339: the mode works with `/background` and `/fork`, and a Session of the mode that is resumed where the mode is off "usually moves to the ordinary tools for good instead of being refused".

## Interfaces

Consumes (exists at this ticket's base):
- `the REPL tool, with a context that lives as long as its Session, a host that runs each nested call under its own decision, and the switch that turns REPL mode on` (from 23)
- The start of the shell, the permission prompts, `/background`, `/fork` and resume (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/terminal/repl-mode-120x40.json. (a) The question with Yes, No and Escape, the next start, and the global state file after each. (b) The variable in the user's, the project's and the local settings, with a false word beside a true one, and with a bad value. (c) A script that reads two files, writes one and runs a command: the rows while it runs and after it, in the transcript and with Ctrl+O. (d) The permission prompt of a nested Write left alone for 60 seconds, answered Yes and No, and a message typed while a background agent works. (e) `/background` and `/fork` in the mode, a resume with the mode off, and a resume of an ordinary Session with the mode on. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given the variable and no saved answer, when the shell starts, then the question is drawn with the recorded title, choices, focus and keys. Its text is Ryuzi's own and leaves out the part about auto mode's check (ADR 0107). Yes saves the two keys and turns the mode on, No and Escape start the shell without it and save nothing, and a later start with a saved Yes asks nothing. Verify: a test at the shell seam compares the fixture without the paragraphs.
- [ ] AC3 Given each source of AC1 (b), a saved Yes that cannot be written, and a shell without Git Bash, then the mode is on or off as recorded, with the recorded notice where there is one. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 Given a script that calls tools, then the rows of its calls and of its result equal the recording, also after a resume. Verify: a test at the shell seam compares the fixture.
- [ ] AC5 Given a nested call that asks, then its prompt stands until the person answers, the script waits without running out of time, and No reaches the script as a refusal. Given a typed message while a background agent works, then it is sent as in an ordinary Session. Verify: a test at the shell seam with a clock that the test moves.
- [ ] AC6 Given `/background` or `/fork` in the mode, then the new Session is in the mode too, with an empty script context and the recorded words about that to the Model. Verify: a test at the shell seam reads the next request.
- [ ] AC7 Given a Session of the mode that is resumed with the mode off, then it goes on with the ordinary tools, now and later, and a notice says so. Given an ordinary Session resumed with the mode on, then it keeps the ordinary tools, with the recorded notice. Verify: a test at the shell seam and one at the print seam compare the fixture.
- [ ] AC8 The ledger row of R53 cites the new tests, and its gap names only what 44 holds. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid, the requests and the Session journal out, against the mock Provider.

## Edge cases to pin

- The screen-reader mode reads the question as it reads the other questions of the start.
- The reference starts itself again to enter the mode. Ryuzi turns it on in the same process, and the row that says so is compared only if it stays on the screen.
- A teammate's process stays without the mode (`unattended`), and so does a background Session that was not started from it, unless the recording shows otherwise.
- Another Model chosen with `/model` in the mode: no notice, because any Model that takes tools may use it (ADR 0107).

## Scope

Owns: tools/repl-shell.
Touches shared: the start of the shell, the transcript's rows and the resume of a Session (F06).
Out of scope: Remote Control, the browser and computer use in the mode, which are hosted (F14).

## Open questions

None.
