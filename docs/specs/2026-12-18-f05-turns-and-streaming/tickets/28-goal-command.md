---
id: f05-turns-and-streaming/28
type: story
title: "/goal sets a goal that is checked before a Turn stops"
status: ready-for-agent
blocked_by: []
covers: [R43]
areas: [turn/goal]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: /goal sets a goal that is checked before a Turn stops

## Outcome

`/goal` with a condition sets a goal, `/goal clear` removes it, `/goal` with no argument shows it, and the goal is checked before a Turn stops, in the interactive shell and in print mode. The `modelProposedGoals` setting and the check-in variable (`CLAUDE_CODE_GOAL_CHECKIN_MINUTES` in the reference, `RYUZI_GOAL_CHECKIN_MINUTES` in Ryuzi, by ADR 0004) govern the goals the Model proposes and the check-ins, as the reference does. Demo path: set a goal in the interactive shell and read the recorded check.

## Why

Nothing records the command, and Ryuzi lists it with no effect. Spec: f05-turns-and-streaming R43.

What changed after 2.1.337, which is measured on 2.1.358:

- The condition takes up to 8,000 characters, where 2.1.337 took 4,000 (`chunk-p7298pm7.js`, `Lbo`), and the end says so when only a limit in the condition, such as "or stop after 20 turns", ended the goal (changelog 2.1.354).
- Such a limit of Turns is kept exactly, and not passed or missed by one (changelog 2.1.352).
- After Esc a goal no longer starts a Turn by itself, and no check-in starts one after a usage limit's reset when automatic continuing is off (changelog 2.1.354).
- A copy by `--fork-session` leaves the goal with the original (changelog 2.1.349). The strings of 2.1.358 hold `The original session is still open and keeps its goal. To work toward a goal here, set one with /goal.`

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/goal` is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in the interactive shell at 120x40 and in print mode (`-p "/goal <condition>"`, with `clear` and with no argument). The cases are: `/goal` with a condition, with a condition of 8,000 characters and with one of 8,001, `/goal clear`, `/goal` with no argument before and after a goal is set, a Turn that meets the goal and one that does not, a condition that ends with `or stop after 3 turns` and is not met, Esc during a Turn of the goal with the two minutes after it, a copy by `--fork-session` of a Session with an active goal, a goal set while background work runs (the check-in), `modelProposedGoals` set to `auto`, `alwaysAsk` and `disabled`, and `CLAUDE_CODE_GOAL_CHECKIN_MINUTES` set to a value, to 0, to 10080 and to a non-number. The background work is a background sub-agent, because the comparator's own shell cannot run in the harness sandbox. The fixture records the frames, the command's own text, the check request, the message that carries the check's reason into the next request, whether the Turn stops, and the goal tools the request offers (names, input keys and types). Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded interactive case, when Ryuzi runs it with the variable as `RYUZI_GOAL_CHECKIN_MINUTES`, then the frames, the check request and whether the Turn stops equal the recording. Verify: a test at the interactive seam compares the fixtures.
- [ ] AC3 Given a goal and a resumed Session, then the goal is kept or dropped as recorded. Given a copy by `--fork-session`, then the goal stays with the original, the copy has none, and the recorded line says so. Verify: a test at the interactive seam compares the fixture.
- [ ] AC4 Given Esc during a Turn of a goal, then no Turn starts by itself after it, also when the check-in's time comes. Given `or stop after 3 turns`, then the third Turn is the last, and the end says that only the limit ended it. Given `autoContinueAtUsageLimit` off, then no check-in starts a Turn after a usage limit's reset. Verify: a test at the interactive seam, with a clock the test sets, counts the requests.
- [ ] AC5 Given each recorded print case, then stdout, stderr, the exit status and the requests equal the recording. The command's own texts are short functional messages and are compared verbatim, with the assistant's name written as Ryuzi's (ADR 0003): the reference's ``No goal set. Usage: `/goal <condition>` ``, `Goal set: <condition>`, `Goal active: …`, `Goal cleared: <condition>`, `No goal set` and `Goal condition is limited to N characters (got M)`. Verify: a test at the executable seam compares the fixture.
- [ ] AC6 Given a goal in either mode, then the check request and a check-in go only to the Provider of the Turn's Active Model, none is sent after a Provider selection until a new prompt is submitted, and the instruction that the check sends is Ryuzi's own wording to the same behaviour (ADR 0025): the tests compare its position and the facts the recording lists (the condition, the conversation it judges, the form of the answer), not its characters. Verify: the tests of AC2 and AC5 assert the destination of every request, a test selects another Provider in a Session with history and sees no request before the next prompt (ADR 0001, ADR 0007), and the review of the diff finds no copy of the reference's instruction.
- [ ] AC7 Given `modelProposedGoals` in a project or local settings file of the workspace, then it has no effect, and from the user's settings, policy or a flag it has the recorded effect for each of its three values. The goal tools the request offers keep the recorded names, input keys and types, and their descriptions are Ryuzi's own wording (ADR 0025). Verify: a test at the interactive seam compares the fixture, and a test at the executable seam asserts the tools offered under each value.
- [ ] AC8 The ledger row of R43 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`; the print cases at AS1 of the root spec (argv, pipes and a fresh profile, observed through stdout, stderr, the exit status and the requests the mock Provider received). A run that the recording gives no `--model` gets `--model claude-opus-5-5` (ADR 0020). The recorded lengths of the comparator's own prose are not compared (ADR 0025).

## Scope

Owns: turn/goal.
Touches shared: the command list (one entry loses its no-effect mark) and the Turn's stop point.
Out of scope: how the command list shows it (F03), the `prompt` hook type (f10/R24), and the record that keeps a goal in the Session beyond what AC3 needs: its form follows the recording, as the other records of the journal do (F06).

## Hints (may be stale)

The reference registers it in chunk-j4tysghb.js as a `local-jsx` command for the shell and as a `local` command for print mode, and chunk-590kkf5r.js holds the print texts. The setting text of `modelProposedGoals` is in chunk-w5hzhzjk.js: it says `auto` is the default, that `/goal` works under every value, and that only user, policy and flag sources are read. The check-in variable is an integer from 0 to 10080 (chunk-gw03y702.js).

## Open questions

None.
