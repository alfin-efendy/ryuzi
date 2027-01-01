---
id: f02-terminal-interaction/178
type: story
title: "The spinner takes its tips from every place and names the effort"
status: ready-for-agent
blocked_by: []
covers: [R24]
areas: [screen/spinner-tips-and-words]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 178: The spinner takes its tips from every place and names the effort

## Outcome

The tip under the spinner comes from each place that the settings allow, in both renderers, and the words beside the time say how hard the Model thinks. Demo path: set the effort to high, let the mock Provider think for five seconds, and read `thinking with high effort`.

## Why

R24 was compared for the user's settings at 120x40 in fullscreen alone. The source draws three things in the row that Ryuzi does not draw (chunk-d6s07s7y.js `gS` and `RS`, chunk-7n4mfxe1.js): the effort after the words for thinking, ` with high effort`; `picking the thought back up`, with `(2 of 3)` from the second attempt on, while a reply that reached the output limit goes on; and the time of a running tool, `running tool for 3s` and then `ran tool for 3s`, under a condition that the recording settles. Spec: f02-terminal-interaction R24.

## Interfaces

Consumes (exists at this ticket's base):
- The spinner row with its words, its token count and its tips (existing).
- The effort of the Session and the follow-up after the output limit (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a Turn is held for 40 seconds with a second Turn behind it, with `spinnerTipsOverride` without `excludeDefault`, in the project's settings with tips, a label and a `tipsFile`, with a `tipsFile` that is an absolute path, in the classic renderer and at 80x24, then the spinner row and the tip row of both Turns are recorded. Verify: the new fixture tests/fixtures/terminal/spinner-tips-places-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the Model thinks for 50 seconds at each effort level, without an effort, on a Model without effort levels and with `/effort` changed during the Turn, when a reply ends at the output limit inside its thinking once and twice, and when one tool, two tools and no tool run for 5 seconds, then the spinner row is recorded each second. Verify: the new fixture tests/fixtures/terminal/spinner-words-120x40.json exists, names the reference build, and `make docs-check` accepts it. A case that starts a shell is marked as the header asks.
- [ ] AC3 Given each place of the first fixture, then the tip row shows the recorded tip and label, or none, in both renderers and sizes. Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 Given each effort of the second fixture, then the words name it as recorded, the words for a finished thought do not, and the row is cut as recorded at 80 columns. Given an OpenAI Model with effort levels, then its own level stands there. Verify: a test at the terminal seam for both.
- [ ] AC5 Given a reply that goes on after the output limit, and a tool that runs longer than two seconds, then the row says what the recording shows, or nothing where it shows nothing. Verify: a test with a controlled clock and one at the terminal seam.
- [ ] AC6 The ledger row of R24 has the state `delivered` with the fixtures and tests, or `partial` with a gap that names only what other tickets build: the stall row (f05-turns-and-streaming/10), a `--settings` file with other keys too (f09-settings-and-policy/03) and managed settings (f09-settings-and-policy/26). Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- A sub-agent that runs within its call: whose effort the row names.
- Reduced motion: the words change, the glyph rests.

## Scope

Owns: screen/spinner-tips-and-words.
Touches shared: the spinner row (one part of its text), which f05-turns-and-streaming/10 also changes.
Out of scope: the stall row (f05-turns-and-streaming/10), the completion row (F05), and the texts of the reference's own default tips.

## Open questions

None.
