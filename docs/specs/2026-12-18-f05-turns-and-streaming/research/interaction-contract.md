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

