---
id: f08-actions-and-tools/08
type: story
title: "AskUserQuestion matches its recordings and its timeout"
status: ready-for-agent
blocked_by: [32]
covers: [R20]
areas: [tools/ask-user-question]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: AskUserQuestion matches its recordings and its timeout

## Outcome

A question that nobody answers within `askUserQuestionTimeout` auto-continues with the answers selected so far, as the reference does, and the Model is told that nobody answered. Demo path: set the timeout to 60s in the user settings, ask a question in the shell, leave it unanswered, and compare the countdown, the dialog and the result with the recording.

## Why

`askUserQuestionTimeout` is not measured and not read. The four recordings that this ticket named before, `tests/fixtures/authorization/ask-user-question-digits-120x40.json`, `ask-user-question-edit-ctrlg-120x40.json`, `ask-user-question-other-navigation-120x40.json` and `ask-user-question-stopped-120x40.json`, are already compared, by `apps/cli/src/adapters/input/tui/tests/question_recordings.rs` (`question_digits`, `question_edit_ctrlg`, `question_other_navigation`, `question_stopped`), and the ledger row of R20 lists those tests. They hold the dialog of 2.1.337; 32 brings the dialog of 2.1.358, which the countdown is drawn in, so this ticket waits for it. Spec: f08-actions-and-tools R20.

The comparator's description of the setting (`chunk-w5hzhzjk.js`): the idle time before the questions in the terminal auto-continue with any answers selected so far, `60s`, `5m`, `10m` or `never`, and with it unset the terminal does not auto-continue. When a question auto-resolves, the tool's result carries `afkTimeoutMs`, the number of milliseconds of idle (`chunk-8a0csnnw.js`). The comparator also draws a countdown over the last 20 seconds (`chunk-7efwbsvy.js`, the default of `countdownThresholdMs`).

The two question variables `CLAUDE_CODE_QUESTION_EXTENDED` and `CLAUDE_CODE_QUESTION_OPTIONAL_DESCRIPTIONS` are not built here. The comparator turns them on only when `CLAUDE_CODE_ENTRYPOINT` names an SDK or desktop host (`sdk-ts`, `sdk-py`, `sdk-cli`, `local-agent`, `claude-desktop`, `claude-desktop-3p`) or the Session is remote (`chunk-sk23fbq3.js`), so a terminal dialog never shows the extended question kinds. Their effect is on a host's protocol, which waits for Ryuzi's own hosts ([ADR 0076](../../../adr/0076-wait-for-ryuzis-own-hosts-for-capabilities-that-need-a-host-or-the-vendors-services.md)).

Words, by [ADR 0025](../../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) and [ADR 0079](../../../adr/0079-word-the-prose-sent-to-the-provider-for-each-provider.md): the result text for a question that nobody answered has a functional opening, `No response after <n>s`, where `<n>` is the idle time in seconds, rounded. The guidance after it is Ryuzi's own wording. Its facts are that the user may be away from the keyboard, that the Model proceeds on its best judgment from the context so far, and that it may ask the question again later.

## Interfaces

Consumes (exists at this ticket's base):
- `the question dialog of 2.1.358, without previews and without the chat row` (from 32)
- The setting key `askUserQuestionTimeout`, which Ryuzi's settings reader already accepts (`crates/ryuzi-engine/src/adapters/output/settings.rs`, existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `askUserQuestionTimeout` is recorded as fixtures, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in the shell at 120x40: the setting `60s` in the user settings with a question left unanswered, with some options selected and with none, the same with the setting `never` and with the setting unset (a wait past 60 seconds, recorded with the grid at the start of the countdown and at its end), and the same setting in the project's local settings file. Each fixture states the grid, the keys, the tool result and the Session's journal. The pull request states whether the dialog auto-continues in a plain terminal Session, and names the recording steps and the reference build used. Verify: manual: the fixtures exist.
- [ ] AC2 Given `askUserQuestionTimeout` of `60s` in the user settings and nobody answering, when the idle time is reached, then the countdown, the dialog and the answers carried on equal the recording, and the tool result carries `afkTimeoutMs` as recorded. Given `never` or the setting unset, then the dialog stays as it is. Given the setting in a file that the recording shows is ignored, then it has no effect. Verify: a test at the shell seam compares the fixtures, with the stream ticks controlled.
- [ ] AC3 Given a question that auto-continued, when the Model's next request is built, then the result text opens with the functional sentence above and carries the facts of the guidance, as the recording shows them. Verify: a test at the shell seam compares the request's `tool_result` for the opening and the facts.
- [ ] AC4 The ledger row of R20 in `ledger.md` has the state `partial`, with the new tests as proof and a gap that names `CLAUDE_CODE_QUESTION_EXTENDED`, `CLAUDE_CODE_QUESTION_OPTIONAL_DESCRIPTIONS` and the extended question keys as waiting for Ryuzi's own hosts (ADR 0076). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider, with the clock advanced by controlled stream ticks.

## Scope

Owns: tools/ask-user-question.
Touches shared: none.
Out of scope: the form of the dialog and a typed answer (32), the keys that drive the dialog (F02), the settings panel row for the timeout, and the extended question kinds.

## Open questions

None.
