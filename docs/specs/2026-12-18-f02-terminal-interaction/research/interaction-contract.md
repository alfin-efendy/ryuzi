# Interaction contract

This is a behavioral design, not a screenshot specification. The product design owns state and policy; terminal measurements will fix exact geometry, colors, text, shortcuts and timing. A candidate command descriptor distinguishes classic and fullscreen rendering. Do not assume one alternate-screen widget tree can reproduce both.

## Screen regions

| Region | Responsibilities and measurements |
| --- | --- |
| History viewport | Distinguish user turns, assistant blocks, code, tool requests/results, diffs, failures and notices. Measure wrapping, expansion, scroll anchoring, selection, copy/export and what remains in terminal scrollback. Visible notices are not automatically Conversation History. |
| Composer | Preserve draft, cursor and selection during completion, model selection, errors and resize. Characterize multiline input, paste, mentions/attachments, prompt history, Unicode width and navigation at line boundaries. |
| Status and progress | Show active destination, activity, tool state, context/usage and actionable errors where applicable. Transient updates must not duplicate committed output or steal keyboard focus. |
| Selector or confirmation | Own focus while open. Show choices, filter, highlighted row, help and destructive/transfer consequences. Back, cancel and accept are distinct; input in a modal must not also submit the composer. |
| Terminal lifecycle | Preserve readable output in narrow viewports, classic/fullscreen modes and accessible output. Verify cursor visibility, color handling, interrupted draw, resize, return to shell and panic/error cleanup on a real terminal. |

## First characterization cases

| Case | Drive | Compare |
| --- | --- | --- |
| Terminal lifecycle | Launch, resize during a selector, cancel and exit at two fixed terminal sizes | Cell grid, style, focus, cursor and shell scrollback after exit |
| Composer | Type a multiline prompt with wide characters, paste text, open/dismiss completion, edit again | Unsubmitted draft and cursor position as well as visible rows |
| Turn | Release two provider chunks on separate ticks; interrupt a second turn | Intermediate frames, one final reply, cleanup, no late delta on the next turn |
| Destination | Execute the multi-provider scenario; repeat after access loss and with a duplicate bare ID | Inspect payloads at the Provider seam. Login, selection and consent make no chat request; a helper cannot be the first transfer after consent. |
| Detached task | Detach, close the client, reach an approval, reattach with an output cursor, then deny or stop | Task survives client exit, no second writer or duplicated output, and no effect while approval is pending. |
| Action | Request a change to a disposable file; deny it, then approve a separate reviewed change | Preview, disk content before/after, action result, Conversation History and policy decision |
| Recovery | Persist, terminate mid-turn, reopen, fork and restore a checkpoint | Correct Session, valid history prefix, unchanged parent and no repeated external effect |
| Script | Run deterministic text, JSON and streamed responses plus invalid input through a pipe | Exact records, ordering, stderr and exit status; no terminal decoration |
| Conditional feature | Disable its dependency, then use a controlled integration that fails or disconnects | Visibility, error and recovery; no false success or unapproved fallback |

For terminal proof, pair Ratatui `TestBackend` frame checks with Windows pseudo-terminal runs. Control input, viewport, event order, model output and clock. Normalize only agreed product identity differences; label unmeasured screens and other platforms unverified.

## 2026-12-17 — Cancel, exit and scroll in the interactive shell

The owner reported these defects on 2026-12-17 after running the shell.

Esc and Ctrl+C always pass the gates that hold back early input, even before the question is drawn. The first Ctrl+C closes an open panel, or goes back one level in a nested panel, and arms exit. The `Switch model?` question keeps its own two presses to cancel. In a start-up dialog the first Ctrl+C shows `Press Ctrl-C again to exit` and a second within 800 ms exits (`trust-decline.json`). The interval runs between the two key reads.

The event thread polls for the first journal write when a Turn is withdrawn or replaced. To stop a background command, Ryuzi kills it first, allows up to 40 ms for its output to finish and waits out any remaining delay off the input thread.

In fullscreen the mouse wheel scrolls the conversation three rows per notch. Scrolling a tall panel leaves the conversation in place. The classic renderer ignores wheel input.

## 2026-12-17 — Tool hooks in the shell, background sub-agents and the question dialog

**Question dialog keys.** In the AskUserQuestion dialog digits act like Enter on a single-select question: a choice's digit picks it and advances, the Other digit focuses Other (where digits are text), the Chat digit chooses Chat, and digits outside the range do nothing; on the Review page 1 picks Submit answers and 2 picks Cancel, while multi-select choices ignore digits. Ctrl+G on the focused Other input opens the editor on its text (`Dialog::edit_other` in `apps/cli/src/adapters/input/tui/question.rs`, `Conversation::on_other` and `Conversation::edit_other` in `apps/cli/src/adapters/input/tui/conversation/key_handling.rs`); Ctrl+G on the Chat row does nothing. On a multi-select question's Other input Tab moves focus to Next and Shift+Tab moves it back to the previous option, keeping Other's text and check; on other rows Tab and Shift+Tab move between question pages as before. Option previews and notes are not built: a call whose options carry a `preview` is refused with the text `UNSUPPORTED` (`crates/ryuzi-engine/src/application/tools/question.rs`).
