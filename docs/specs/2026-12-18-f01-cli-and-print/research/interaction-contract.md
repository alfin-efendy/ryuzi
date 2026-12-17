## Entry and presentation

| Entry condition | Route | Observable contract |
| --- | --- | --- |
| Help, version, invalid invocation or a management subcommand | CLI parser and command handler | Correct usage, aliases, required arguments, stdout vs stderr and exit code; no chat turn or TUI initialization just to print help |
| Interactive terminal | Initialize workspace/profile, evaluate applicable first-run or trust prompts, create or resume Session, then focus composer | Prompt order, initial focus, instructions, status, terminal mode and scrollback match characterized fixtures |
| Print mode with a prompt or stdin | Non-interactive adapter over the same turn use case | No cursor-control UI or accidental secret prompt; requested encoding, ordering, termination and errors are script-compatible |
| Structured bidirectional input | Validate input records and correlate responses/control requests | Malformed input fails without executing an action; diagnostics do not corrupt the output stream |
| Attach to existing work | Resolve task/session identity and permissions before subscribing | Show existing state and subsequent output without starting a duplicate job; detach and stop have distinct effects |

Print mode has text and structured input paths, and text, single-result JSON and streamed JSON output paths. Characterize support for partial messages, control replies, hook events, replay, schema constraints, budget limits, EOF and interrupted producers. Only the output codec writes result bytes to stdout. Keep diagnostics on the contracted channel; a log entry must never break structured output. Do not invent field names or numeric exit codes before recording fixtures.

