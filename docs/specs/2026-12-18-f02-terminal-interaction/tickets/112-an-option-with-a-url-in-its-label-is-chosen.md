---
id: f02-terminal-interaction/112
type: story
title: "A click on an option with a URL in its label chooses it"
status: ready-for-agent
blocked_by: [111]
covers: [R22, R65]
areas: [screen/option-label-urls]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 112: A click on an option with a URL in its label chooses it

## Outcome

A click on a prompt's option chooses it even where the label shows a URL. Ctrl or Alt makes no difference. Demo path: let the model ask a question whose first option is `https://example.invalid/a`, then click the URL. The question is answered.

## Why

`Shell::mouse` looks for a link before it looks for an option. A plain click on a URL in a label therefore chooses nothing, and Ctrl+click opens the browser instead of answering. The reference gives the click to the option first. Evidence: finding 3 of the spec verdict in the third final review. Spec: f02-terminal-interaction R22 and R65.

## Interfaces

Consumes:
- A press carries whether it brought the window to the front. (from 111)
- A click on an option reports whether the option took it, ignored it as stray or was not there. (from 111)
- One lookup that takes a screen cell and gives the URL under it (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `option-label-urls-120x40.json` in `tests/fixtures/terminal/` first. Set `BROWSER` to a stand-in program that only logs its arguments, so that no window opens. Verify: the fixture gives the logged URL or its absence, the screen and the requests after each case listed under Edge cases to pin, with build 2.1.337, the evidence id and the inputs.
- [ ] AC2 Given a click on an option whose label shows a URL, then the shell chooses the option and opens nothing, with or without Ctrl or Alt. The trace is the release branch of `handleMouseEvent` in `chunk-jejvrp4j.js`: it follows a link only when `dispatchMouseClick` returned `"unhandled"`. Verify: adapter tests in `apps/cli/src/adapters/input/tui/tests/option_clicks.rs` replay AC1 for a question and a Permission prompt.
- [ ] AC3 Given a click with Ctrl on such an option before its 300 ms have passed, then the shell neither chooses the option nor opens the URL. Verify: an adapter test with a controlled clock replays that case of AC1.
- [ ] AC4 A URL in a row of the prompt that is no option opens as it does today. A click on a link in an openable result still neither opens nor closes that result. Verify: replay AC1, and the adapter tests of `reply_links.rs` pass unchanged.
- [ ] AC5 This ticket changes the terminal test target `terminal_questions`, where one launch with `RYUZI_NO_BROWSER=1` clicks a URL in an option's label. `terminal_selection`, `terminal_reply_links`, `terminal_tool_rows`, `terminal_default_renderer` and `terminal_walkthrough` still pass. Verify: run them on conhost and report the results.
- [ ] AC6 R22 and R65 in the ledger name the new tests and lose the gap about a URL in an option's label. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

AS2 on conhost at 120x40 with the stock `tools/conpty-capture` harness (ADRs 0001 and 0083), raw SGR mouse reports and the loopback mock Provider. Keep raw captures outside the repository. No test opens a browser.

If a recording disagrees with the trace, follow the recording's cells, pin them with a test and report the difference from the trace.

## Edge cases to pin

AC1 records these cases:

- A question with a URL in an option's label: a plain click, a Ctrl+click and an Alt+click on the URL.
- The same question with the URL in the option's description.
- A Permission prompt whose option names a URL, if one can be reached: the same three clicks.
- A Ctrl+click on the URL before the option's 300 ms have passed.
- A Ctrl+click on a URL in a row of the prompt that is no option.

## Scope

Owns: screen/option-label-urls.
Changes most: the release branch of `Shell::mouse` in `shell.rs`.
Touches shared: `conversation/clicks.rs`.
Out of scope: the activating click (111), and links outside prompts.

## Hints (may be stale)

The release branch looks up `link` first and `option` after it, at about line 1270 of `shell.rs`.

## Open questions

None.
