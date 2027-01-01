---
id: f02-terminal-interaction/180
type: story
title: "A slow or broken spell checker holds nothing up"
status: ready-for-agent
blocked_by: []
covers: [R53]
areas: [composer/spelling-faults]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 180: A slow or broken spell checker holds nothing up

## Outcome

A checker that answers late, writes nonsense or ends by itself leaves the composer usable, and no process of it stays behind. Demo path: put a stand-in on `PATH` that answers after twenty seconds, type `teh`, submit the prompt and leave. Nothing waits, and the process is gone.

## Why

The limits that Ryuzi keeps are read from the source and unit-tested alone (chunk-7efwbsvy.js `dbt`: 3,000 ms for the banner, 15,000 ms for an answer, one restart after 1,000 ms, three unanswered requests, 128 code units). No recording shows a slow, failing or crashing checker, a paste chip, the 256-colour level or another size. Spec: f02-terminal-interaction R53.

## Interfaces

Consumes (exists at this ticket's base):
- The spelling worker and its marks, and the stand-in `tools/spell-peer` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given a variable that names a fault, then `tools/spell-peer` shows it: no banner, a wrong banner, a late banner, a late answer, an answer of another form, an end after the first answer and an end at each start. Verify: its own tests, and its README names each fault.
- [ ] AC2 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with the stand-in on `PATH`, when each fault of AC1 meets a draft with two misspelled words, when a word is corrected before its late answer comes, when the draft holds a paste chip and a word of 129 characters, in the classic renderer a word after a joined emoji, at 256 colours and at 80x24, then the marks, their times and the stand-in's log are recorded. Verify: the new fixture tests/fixtures/terminal/draft-spelling-faults-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC3 Given each fault, then the marks equal the recording, the checker is started as often as recorded, and after the last failure no word is marked and nothing is asked. Verify: a test at the terminal seam compares the fixture, and the limits keep their unit tests on a controlled clock.
- [ ] AC4 Given a checker that never answers, then typing, Enter, a Turn and the exit wait for nothing, and after the exit no process of the checker is left. Verify: a test looks for the process.
- [ ] AC5 Given a real `aspell` or `hunspell`, then `teh` is marked and `the` is not. Verify: an `#[ignore]` test that takes the program from a variable. The pull request says whether it ran, and with which version. The state of the row does not wait for it.
- [ ] AC6 The ledger row of R53 has the state `delivered` with the fixture and tests, or `partial` with a gap that names only managed settings (f09-settings-and-policy/26). Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- The checker's output is not valid UTF-8.

## Scope

Owns: composer/spelling-faults.
Touches shared: `tools/spell-peer`.
Out of scope: the suggestions of a checker, which no row names, and managed settings (f09-settings-and-policy/26).

## Open questions

None.
