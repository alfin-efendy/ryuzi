# P52: Collect answers with AskUserQuestion

ID: P52

Status: needs-triage

Milestone: M4

Families: F02, F05, F08

Seams: S1, S2, S3, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: pending

Integrated: pending

Blocked by: [P20](34-approve-or-deny-a-particular-action.md) and accepted comparator contracts for each mode under [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

Let the user answer a question during a Turn. The response belongs to that call and cannot approve a separate Action.

- [ ] Compare one question, several questions, single and multiple choices and free text. Check navigation, edits, focus and the review step against the terminal fixture.
- [ ] Inspect the next request for the selected answers and the original tool-use ID. Cancel before submitting and interrupt while waiting. Neither may send an invented answer or deliver a late selection to a new Turn.
- [ ] Characterize malformed options and a pipe with no interactive input. Compare tool availability, refusal or result and exit behavior. Any control-client exchange also needs P34 and C11 evidence.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md), [C05](05-characterize-turn-streaming-and-interruption.md), [C08](08-characterize-action-authorization.md). Compare at the [approved seams](../spec.md#testing-decisions-acceptance-seams) and record remaining gaps in the [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-13. Initial scope from the rewrite request and a static reading of the 2.1.337 reference. Verify the tool surface, inputs and negative paths with project-owned fixtures before clearance.
- 2026-12-14, the comparator's AskUserQuestion dialogs and answers are recorded in `fixtures/authorization/ask-user-question-single-and-other-120x40.json`, `fixtures/authorization/ask-user-question-three-questions-120x40.json`, `fixtures/authorization/ask-user-question-stopped-120x40.json`, `fixtures/authorization/ask-user-question-preview-notes-120x40.json`, `fixtures/authorization/ask-user-question-invalid-and-modes-120x40.json` and `fixtures/authorization/ask-user-question-print.json` (evidence `57ad5dcb-2a87-48d1-a91d-622bc1302030`). They cover Other, multi-select, review, previews and notes, Escape and Chat about this, validation and mode decisions. A later Bash call still asks separately. Plain print leaves the tool unavailable. Ryuzi's dialog and answer handling remain open, as do Ctrl+C, review cancellation, earlier-page edits, interrupted resume, smaller terminals, preview variants, stream-json, control-client behavior, subagents and repeated runs.

- 2026-12-14, Ctrl+C once or twice leaves the comparator’s AskUserQuestion dialog on screen and the Turn running (evidence `14df673f-1033-4988-94e4-e99ccb1e961b`). The dialog stays open even with the two presses 300 ms apart, and no hint appears. The build follows with the dialog.

- 2026-12-14, AskUserQuestion now offers one question with two to four choices in an interactive Workspace, including a resumed Session. Enter submits the focused option or nonblank Other text, and Other accepts typing and paste. The reply carries the answer under the original call ID and a later Bash call still needs its own approval. Escape stops the Turn and carries rejection into the next prompt. Chat about this requests clarification at once. Ctrl+C once or twice leaves the question and Turn active (evidence `14df673f-1033-4988-94e4-e99ccb1e961b`). Plan mode shows the Session’s plan path, dontAsk refuses the call and print omits the tool but returns a disabled-tool result if called (`fixtures/authorization/ask-user-question-single-and-other-120x40.json`, `fixtures/authorization/ask-user-question-stopped-120x40.json`, `fixtures/authorization/ask-user-question-invalid-and-modes-120x40.json` and `fixtures/authorization/ask-user-question-print.json`, evidence `57ad5dcb-2a87-48d1-a91d-622bc1302030`). Ryuzi uses its own description under ADR 0025 and is deliberately narrower than the comparator at validation. The advertised schema still includes those forms. Calls with several questions, multiSelect or previews return an error requesting one single-choice question without a preview, and the reserved `[No preference]` label is refused with the comparator’s text. Several questions and their review, multiSelect, previews and the external editor hint remain open. Bypass has unit coverage only, and stream-json control clients, subagents, interrupted resume and live timing on small terminals remain unverified.
- 2026-12-14, AskUserQuestion now takes keys only after its frame is written. Keys already read or still in the terminal buffer when the frame is recorded stay on the composer side. If a panel covers the dialog or the session changes renderer, the question must be drawn again before it takes keys. A paste keeps the side of its first byte through the terminator. Only a read of exactly one Ctrl+C after at least a quiet second abandons a stalled paste, which is deliberately stricter than the comparator’s timer found by static reading. `fixtures/authorization/turn-keys-120x40.json` (evidence `520208d8-a9fe-469f-9790-38f55359bdb5`) measures early input and panel focus for permission questions, and `src/adapters/input/tui/terminal.rs` checks the shared boundary for both question types. Exact live timing and Unix input remain unverified. A lone early Escape can still consume a later key or interrupt a Turn at the bounded wait for a split paste opener.
