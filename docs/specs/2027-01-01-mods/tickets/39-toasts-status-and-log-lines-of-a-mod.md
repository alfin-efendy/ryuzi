---
id: mods/39
type: story
title: "A mod shows a toast, a status and a line in the transcript"
status: ready-for-agent
blocked_by: [24]
covers: [R34, S5]
areas: [mod-lines]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: A mod shows a toast, a status and a line in the transcript

## Outcome

A mod tells the user something in one line: for a few seconds, until it changes, or for good in the transcript. Demo path: run a mod whose command calls `$.ui.toast('3 checks failed')`, `$.ui.status('3 of 9')` and `$.ui.log('done')`, and see the three places.

## Why

Both published mods report this way while their panes are closed. Spec: mods R34, S5.

## Interfaces

Consumes (exists at this ticket's base):
- the event `session.start` and the members `$.plugin`, `$.ui.log` (from 01)
- `$.ui.open`, `$.ui.close` and `$.ui.invalidate` (from 24)
- The line of notices above the prompt, the transcript and the footer (existing).
Produces (exact, because 40, 43 and 45 build on it):
- `$.ui.toast` and `$.ui.status`, and `$.ui.log` as a dim line of the transcript

## Acceptance criteria

- [ ] AC1 Given `$.ui.toast('x')` in fullscreen, then a small box at the top right of the transcript has the plugin's name, dim, and the text. It goes after 4 seconds, or after `timeoutMs`. A newer one stands beneath it. Verify: a test at AS2.
- [ ] AC2 Given the classic screen or `place: 'bar'`, then the text stands in the line of notices above the prompt without the plugin's name. With a `key`, the next text with that key takes its place, and `undefined` with the key takes it away. Of two lines, the one with the priority `medium` is shown before the one with `low`. Verify: a test at AS2 for both.
- [ ] AC3 Given `key` or `priority` without `place: 'bar'`, then the call throws. Given `undefined` without a key, then the mod's toast goes. Verify: a test at AS5 and one at AS2.
- [ ] AC4 Given the pointer over a toast, then it stays as long as the pointer does. Given a click, then it goes at once. Verify: a test at AS2.
- [ ] AC5 Given a shown pane that was opened with `holdToasts`, then no toast is drawn, and after the pane has closed they come, each for its whole time. Given 120 toasts at once, then 50 are on the stack and 50 wait, and the oldest waiting ones are lost. Verify: a test at AS2 and one at the host's interface with a clock of its own.
- [ ] AC6 Given `$.ui.status('x')` of two mods, then each has a dim row directly above the footer, cut at the screen's width, until `undefined` takes it away. Verify: a test at AS2.
- [ ] AC7 Given `$.ui.log('x')` in the shell, then a dim line stands in the transcript, and with `{ to: 'debug' }` only in the debug log. Of a text of 3,000 characters the first 2,000 are drawn. The line is not sent to the Model. Verify: a test at AS2 and one at AS3.
- [ ] AC8 Given a print run, then `toast` and `status` write one line each to the debug log and nothing to stdout. Verify: a test at AS5.

## Test seam

AS2 of the root spec for the lines, AS5 for a print run, and AS3 for what the Model gets.

## Edge cases to pin

- A line end or a control character in a text: the toast and the status stay one line.
- A mod that is switched off takes its status and its toasts with it, and its log lines stay.
- In the classic screen a log line goes into the scrollback once.
- `position` is taken and changes nothing.

## Scope

Owns: mod-lines.
Touches shared: the line of notices, the transcript and the footer.
Out of scope: `$.ui.notify` and `$.ui.notice`, which are missing parts.

## Open questions

None.
