# Interaction contract

This is a behavioral design, not a screenshot specification. The [product design](001-product-design.md) owns state and policy; terminal measurements will fix exact geometry, colors, text, shortcuts and timing. A candidate command descriptor distinguishes classic and fullscreen rendering. Do not assume one alternate-screen widget tree can reproduce both.

## Entry and presentation

| Entry condition | Route | Observable contract |
| --- | --- | --- |
| Help, version, invalid invocation or a management subcommand | CLI parser and command handler | Correct usage, aliases, required arguments, stdout vs stderr and exit code; no chat turn or TUI initialization just to print help |
| Interactive terminal | Initialize workspace/profile, evaluate applicable first-run or trust prompts, create or resume Session, then focus composer | Prompt order, initial focus, instructions, status, terminal mode and scrollback match characterized fixtures |
| Print mode with a prompt or stdin | Non-interactive adapter over the same turn use case | No cursor-control UI or accidental secret prompt; requested encoding, ordering, termination and errors are script-compatible |
| Structured bidirectional input | Validate input records and correlate responses/control requests | Malformed input fails without executing an action; diagnostics do not corrupt the output stream |
| Attach to existing work | Resolve task/session identity and permissions before subscribing | Show existing state and subsequent output without starting a duplicate job; detach and stop have distinct effects |

## Screen regions

| Region | Responsibilities and measurements |
| --- | --- |
| History viewport | Distinguish user turns, assistant blocks, code, tool requests/results, diffs, failures and notices. Measure wrapping, expansion, scroll anchoring, selection, copy/export and what remains in terminal scrollback. Visible notices are not automatically Conversation History. |
| Composer | Preserve draft, cursor and selection during completion, model selection, errors and resize. Characterize multiline input, paste, mentions/attachments, prompt history, Unicode width and navigation at line boundaries. |
| Status and progress | Show active destination, activity, tool state, context/usage and actionable errors where applicable. Transient updates must not duplicate committed output or steal keyboard focus. |
| Selector or confirmation | Own focus while open. Show choices, filter, highlighted row, help and destructive/transfer consequences. Back, cancel and accept are distinct; input in a modal must not also submit the composer. |
| Terminal lifecycle | Preserve readable output in narrow viewports, classic/fullscreen modes and accessible output. Verify cursor visibility, color handling, interrupted draw, resize, return to shell and panic/error cleanup on a real terminal. |

## Transition table

| Current state and input | Application decision | Visible result and side effects |
| --- | --- | --- |
| Composing; open slash completion or file mention | Query available commands or permitted workspace candidates | Filter/navigate matches without a provider request. Ambiguous arguments and unavailable commands have measured behavior. Restore the draft if dismissed. |
| Composing; `/login [provider]` | Authenticate without sending Session content | Preserve a usable Active Model. Only an empty Session with no selection can adopt a Default Model. With history but no usable selection, show `/model`; do not preselect a destination. Mask credential input. |
| Composing; choose a Model | With history, ask when the current Provider is different or unknown | Name the recipient and explain that the next submitted prompt will share history. Cancel keeps the previous Model or no selection; accept changes routing only. |
| Selection confirmed; no new prompt submitted | Keep the first-transfer restriction at dispatch, not just in the modal | Local controls still work. Neither manual `/compact` nor a suggestion, autocompaction, retry or subtask may send Session content first. If a remote operation is necessary, report that it cannot run yet. |
| Composing; submit a prompt | Pin destination, build context, begin turn | Show one user turn, then incremental assistant blocks. No duplicate prompt on render, resize or selection change. |
| Streaming; receive text or tool intent | Append a delta or prepare an action | Show partial text before completion. For a tool, show its target and proposed effect; reach a permission decision before side effects. |
| Awaiting permission; deny, cancel or approve | Resolve the pending action once | Denial leaves files/processes untouched. Approval runs only the presented action and returns a correlated result. The following provider request uses only authorized context. |
| Active turn; interrupt, timeout, provider error or late delta | End or cancel the relevant operation; ignore stale updates | Exit busy state, preserve the correct partial/final outcome, restore focus. Retrying is a new explicit action where it could repeat a charge or side effect. |
| Idle; resume, fork, compact or rewind | Choose the Session, context or checkpoint operation, not a display reset | Reopen the correct history, preserve fork ancestry, distinguish summary from source messages, and confirm file restoration scope. Test each operation across restart. |
| Background work; detach or close client | Leave acknowledged detached work with its supervisor, the sole Session writer | Closing the terminal disconnects the observer. An unconfirmed handoff is not a successful detach. |
| Background work; approval needed, reattach or stop | Pause for an authorized decision; resume output after the observer's last seen sequence | With no observer, perform no pending effect. Reattach shows the pending action without duplicate output or a second worker. Explicit stop cancels it and cleans up. |

Key bindings, including the distinction between cancelling a dialog, interrupting a turn and exiting the process, are measurements for each focus state. Do not assign one global meaning to Escape or an interrupt key. A read-only command available in print mode need not use the same presentation as its interactive form.

## Command and stream contracts

Use one command registry recording stable identity, aliases, arguments, completion behavior, required capabilities, allowed modes and action. Discovery consults this registry; execution rechecks availability and policy. Built-ins, workspace contributions and extensions need deterministic collision handling. Measure actual precedence before exposing duplicate names. Do not infer visibility from an identifier embedded in a distribution.

Print mode has text and structured input paths, and text, single-result JSON and streamed JSON output paths. Characterize support for partial messages, control replies, hook events, replay, schema constraints, budget limits, EOF and interrupted producers. Only the output codec writes result bytes to stdout. Keep diagnostics on the contracted channel; a log entry must never break structured output. Do not invent field names or numeric exit codes before recording fixtures.

Resolve `--model` with the [same selection and dispatch rules](001-product-design.md#routing-access-and-consent) as `/model`. A duplicate bare ID produces an ambiguity error and no request; a qualified selector identifies a candidate, not permission to share history. When consent is required and no scoped response channel is available, fail without changing the selection or sending content.

## First characterization cases

| Case | Drive | Compare |
| --- | --- | --- |
| Terminal lifecycle | Launch, resize during a selector, cancel and exit at two fixed terminal sizes | Cell grid, style, focus, cursor and shell scrollback after exit |
| Composer | Type a multiline prompt with wide characters, paste text, open/dismiss completion, edit again | Unsubmitted draft and cursor position as well as visible rows |
| Turn | Release two provider chunks on separate ticks; interrupt a second turn | Intermediate frames, one final reply, cleanup, no late delta on the next turn |
| Destination | Execute the [multi-provider scenario](../../.scratch/multi-provider-chat/spec.md); repeat after access loss and with a duplicate bare ID | Inspect payloads at the Provider seam. Login, selection and consent make no chat request; a helper cannot be the first transfer after consent. |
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
