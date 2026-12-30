---
id: f05-turns-and-streaming/15
type: story
title: "/btw asks a side question while a Turn runs"
status: ready-for-agent
blocked_by: []
covers: [R21]
areas: [turn/btw]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: /btw asks a side question while a Turn runs

## Outcome

`/btw [question]` asks a side question without interrupting the running Turn, as the reference does. Demo path: type `/btw` while a Turn streams and read the recorded answer panel.

## Why

Ryuzi lists the command with no effect. `tests/fixtures/terminal/composer-btw-120x40.json` (an F02 fixture) records a question asked while a Turn is held and one asked while none runs. Nothing records `/btw` with no question. Spec: f05-turns-and-streaming R21.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- `tests/fixtures/terminal/composer-btw-120x40.json` (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/btw` typed with no question, once with no earlier side question in the session and once after an answered one, at 120x40, is recorded as a fixture beside the existing ones, through the measuring harness (the pinned reference build 2.1.337 started in a terminal against the loopback mock Provider, by the rules in `stock/TASK-HEADER.md` of the owner's probe folder). Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given run 2 of `tests/fixtures/terminal/composer-btw-120x40.json`, when `/btw side note TAU` is sent while the main request `Hold on.` is held and `/btw side note SIGMA` was answered before, then the side request is sent and answered while the main request is still held, the panel lists `/btw side note SIGMA` and `/btw side note TAU` above the answer `BTW_TAU_REPLY`, and the main reply `MAIN_TURN_DONE` and its completion row are drawn afterwards, undisturbed. Verify: a test at the interactive seam compares the fixture's rows 33 to 38 and the rows of the main Turn.
- [ ] AC3 Given run 1 of the same fixture, when `/btw side note SIGMA` is sent with no Turn running, then the panel shows the question and `BTW_SIGMA_REPLY`, and Esc closes it and leaves an empty composer. Verify: a test at the interactive seam compares the fixture.
- [ ] AC4 Given both runs, then the main Turn is neither interrupted nor changed: the main request `Hold on.` carries no side exchange, and the session records hold `Hold on.` and `MAIN_TURN_DONE` only. Each side request equals the fixture's `expected.requests` (run 2) or `negativePath.requests` (run 1) by model, stream flag, roles, order and functional text, with the question's text block after a reminder text block. Verify: the same test compares the requests the mock Provider received and reads the session records.
- [ ] AC5 Given the cases of AC1, then the frames equal the recording. Verify: a test at the interactive seam compares the new fixture.
- [ ] AC6 The ledger row of R21 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

Rows are compared as the fixture's `normalizations` say. The footer's mode label is not compared (the reference starts in auto mode and Ryuzi in `default`, ADR 0025), and the product name reads `Ryuzi` where a fixture reads `Claude` (ADR 0003). The side request's reminder text (1326 characters in the reference) is prose sent to the Provider, so it is Ryuzi's own wording (ADR 0025): the test checks that it is the first text block of the side question's user message, not its characters. The system prompt and the environment text are compared the same way.

## Edge cases to pin

- A side question asked while the main Turn waits to retry or runs a tool is not recorded. The test compares only the recorded cases.

## Scope

Owns: turn/btw.
Touches shared: the command list (one entry loses its no-effect mark).
Out of scope: how the command list shows it (F03). The hint row at the foot of the panel and the keys it names, `c` to copy, `f` to fork, `x` to clear history and ⇧←/→ to browse: the recording shows the hints but no effect of the keys, and R21 names none of them, so this ticket draws only the question, the answer and the key `Esc` that closes the panel.

## Hints (may be stale)

The reference registers the command in chunk-apeq4vjx.js as a `local-jsx` command and builds the panel in chunk-pxqmbdp6.js. By that file's source, `/btw` with no question reopens the last exchange when there is one, and otherwise writes the system line `Usage: /btw <your question>`. The recording of AC1 settles both.

## Open questions

None.
