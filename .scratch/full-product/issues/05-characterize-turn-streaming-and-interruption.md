# C05: Characterize Turn streaming and interruption

ID: C05

Status: ready-for-agent

Milestone: M0

Families: F05

Seams: S2, S3

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Observe a partial Turn, interrupt it, then submit another.

- [x] Capture timing/order, terminal outcome, usage and late events with a controlled source. If output cannot be controlled, it is not a golden stream. The [mock provider](../../../tools/mock-provider/README.md) holds each stream and releases one SSE event per tick, or answers with an error status or a dropped connection. It logs every event it writes and any connection the client closes.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.
- [ ] Not yet measured: the stderr retry notice when stderr is a terminal, and errors and retries in interactive mode. Also open: interrupts before the first event, during a tool call or during a retry wait, Esc with a draft, thinking and tool-use blocks, the classic renderer, 80x24, and Windows Terminal itself.

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- The comparator binary's pin was checked before and after every run.
- Profile (`CLAUDE_CONFIG_DIR`), home (`HOME`, `USERPROFILE`), app data, `TEMP`, `TMP` and the workspace are new for each run. Home is the workspace's parent. The probe root is a top-level directory of a drive other than the system drive, outside the account's home directory. Before each run the driver confirmed that no directory between the workspace and the drive root holds `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git`.
- The environment is built from scratch with a minimal `PATH`, `NO_COLOR=1`, telemetry, nonessential traffic and the autoupdater off, and `NO_PROXY=127.0.0.1,localhost`. `HTTPS_PROXY` and `HTTP_PROXY` point at a loopback logger on the probe's own port, `127.0.0.1:19150`, which it held with exclusive use for the whole session. During every measured run the logger reset each connection; it logged none.
- A dummy key is supplied, and the base URL points at the loopback mock. All Provider requests recorded went to the mock.
- Instruction-file discovery is off (`CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`) in every run, as in the first measurement, so that the conditions match it.
- Print mode: the system variables passed through are `SystemRoot`, `windir`, `SystemDrive`, `ComSpec` and `PATHEXT`. `ProgramFiles` is not set, so `system/init` reports Windows PowerShell as `powershell_path`. Two extra runs of entry 1 with `ProgramFiles`, `ProgramW6432` and `ProgramFiles(x86)` passed through are described in that fixture.
- Print mode: the comparator runs in its own hidden console with stdin at EOF, stdout and stderr piped, and Ctrl+C processing enabled. Console control events come from a helper that attaches to that console right after start. Latencies are measured from the driver's tick or control request, so they are upper bounds. The four runs with a 401 on every attempt ran at the same time as the other print runs; record order and content do not depend on it, only the millisecond figures.
- Interactive mode: [conpty-capture](../../../tools/conpty-capture/README.md) at 120x40, as in C02, with the common Windows system variables passed through, `ProgramFiles` among them, and `WT_SESSION` set. Its `post` step sends the mock's ticks. A first launch completes onboarding and trust; during it the logger answers the two reachability checks under a probe CA (`NODE_EXTRA_CA_CERTS`) and answers every other `CONNECT` with 403. The measured relaunch runs with the logger resetting every connection.
- Every evidence ID in the entries below is new for this measurement, and no fixture cites an earlier capture. The superseded captures (`c99d9a41`, `2e7a46d2`, `ed3230b9`, `dc0617fe`, `0d0dc3b6`, `119540f6`, `0a931250`, `a044a8ce`, `53f75c72`) still hold the account name, two of them also the host name, and none has a `REDACTIONS.md`. They are left unchanged: D9, accepted on `main` as ADR 0011 after this branch's base, requires a redaction plan that names them (owner action).
- Locations come from reading the bundled modules. REA process capture is unavailable on Windows (see C02), so runtime behavior comes from the runs.

### Entries

1. **stream-json, two deltas.** [stream-json-two-deltas](../../../fixtures/print/stream-json-two-deltas.json), evidence `727d90c9-94e7-4dd2-bbac-a2c9ab9fa941`.
   - Invocation: `claude -p "Say hello." --output-format stream-json --verbose`, with stdin at EOF.
   - Preconditions: the mock releases seven events on separate ticks: message start, block start, two text deltas, block stop, message delta, message stop.
   - Observed: `system/init` at startup, before the request.
   - Observed: no record for a delta. The `assistant` record carries the whole block 4-16 ms after the block stops, with stop reason `null` and the message-start usage.
   - Observed: `result/success` 17-35 ms after message stop, then exit 0 with empty stderr. Lines are compact JSON terminated by LF.
   - Negative path: entries 3-6.
2. **Partial messages.** [stream-json-partial-messages](../../../fixtures/print/stream-json-partial-messages.json), evidence `79aaa193-1b05-4489-bf41-7579ba904d48`.
   - Invocation: entry 1 plus `--include-partial-messages`.
   - Observed: `system/status` "requesting" before the request.
   - Observed: one `stream_event` per SSE event, within 2-26 ms of the driver's tick request. The `assistant` record comes just before the block-stop event. The result is unchanged from entry 1.
3. **Interrupting print mode.** [interrupt-held-stream](../../../fixtures/print/interrupt-held-stream.json), evidence `35525bb8-1915-4fe3-894d-459667d2d757`.
   - Preconditions: the mock sends message start 1.5 s after the request, then block start and the first delta 1 s apart, and holds the stream. The control event comes 1.5 s after the delta.
   - Ctrl+C, stream-json: within about 11 ms the comparator writes three records, then exits 0 with empty stderr.
     - An `assistant` record with the partial text and `"aborted": true`.
     - A `user` record with `[Request interrupted by user]`.
     - `result/error_during_execution` with `is_error` true and terminal reason `aborted_streaming`.
   - Ctrl+C, text output: stdout is exactly `Execution error` with no LF. The partial text is not printed. Exit 0.
   - Ctrl+Break: no record after `init`. Exit 0 about 30 ms later.
   - In all three cases the client closed the connection; the mock had written 3 of 7 events.
   - The profile's `.last-cleanup` depends on timing. Housekeeping writes it on a timer set for 5000 ms after start-up, and that timer does not keep the process alive. These runs exited 5.5-6.3 s after start and had the file. In a lifetime check (evidence `e0482248-823d-4f93-8721-249792607984`), message start came 0.3 s after the request. Two runs per variant exited 4.3-5.1 s after start, without the file, and matched in everything else. The print fixtures list the file under `timingDependentAfterExit` and do not compare it.
4. **Retry before streaming.** [retry-before-stream](../../../fixtures/print/retry-before-stream.json), evidence `5788674f-5fec-4724-9528-e722033fbf10`.
   - Preconditions: the mock answers 529, 529, then success; or 500, 500, then success.
   - Observed: three requests to the same destination with identical bodies and headers. `X-Stainless-Retry-Count` stays `0`.
   - Observed: the waits are 500-625 ms and 1000-1250 ms.
   - Observed: stream-json reports `system/api_retry` before each wait (`max_retries` 10, error `overloaded` or `server_error`). Text output prints only the reply.
   - Both formats exit 0 with empty stderr.
5. **401 invalid key.** [invalid-key-401](../../../fixtures/print/invalid-key-401.json), evidence `ef6cd06c-f10f-4ede-b5c8-e7202ae848f0`.
   - **Not a no-retry error.** A single 401 is retried once (`api_retry` with error `authentication_failed`), and the Turn then succeeds with exit 0.
   - With a 401 on every attempt there are 11 requests. The waits double from 500 ms to a 32 s cap, plus up to 25%. That rule alone gives at least 159.5 s, and the runs exited 174-186 s after start, so the run takes about 3 minutes.
   - Text output then prints `Invalid API key · Fix external API key` and LF on stdout, with empty stderr, exit 1.
   - stream-json then ends with a synthetic `assistant` message and a result with `is_error` true and `api_error_status` 401, exit 1.
6. **Connection dropped mid-stream.** [connection-dropped-mid-stream](../../../fixtures/print/connection-dropped-mid-stream.json), evidence `bf6a9f46-bc18-42b5-b3d3-e3b60e4a99ed`.
   - Preconditions: the mock closes the connection after HTTP 200 and either the first delta or message start.
   - Observed: one automatic retry after 500-625 ms (`api_retry` with status `null` and error `unknown`).
   - Observed: the partial text is discarded; only the second attempt's reply is printed. Usage and cost add both attempts. Exit 0, empty stderr.
7. **Interactive streaming, 120x40.** [stream-two-chunks-120x40](../../../fixtures/terminal/stream-two-chunks-120x40.json), evidence `dcca5600-aff7-4a79-95a1-01d78ef1c195`.
   - Invocation: `claude`, relaunched in a prepared profile. The prompt "Say hello." gets a reply of two deltas on separate ticks.
   - **The first chunk is not visible before the final one.** The reply is drawn only when its block stops, even when the first delta ends a line. Static reading agrees. The streaming preview needs reduced motion off and a build flag off. In this build the function that supplies the flag always returns true (`chunk-h49vmghb.js`), so the preview never shows. Only the default reduced-motion setting was run.
   - Spinner row: verb only until the first delta, then elapsed seconds and `↓ N tokens` (characters/4, rounded). The count can lag a delta: 0.45 s after the second delta three of eight runs still showed the first delta's count, until block stop.
   - The footer shows `esc to interrupt` during the Turn. The title shows a spinner. Block start changes nothing on screen.
   - **The effort row and `← for agents` follow a launch timer, not the Turn.** Both end about 10 s after the composer's first frame: last seen 9.87-9.90 s, gone by 10.12-10.15 s. Runs whose Turn ended at about 3.6 s still showed both after message stop, and a run still streaming at 10 s lost them mid-Turn. Runs that submitted after 12 s never showed them. C03 records the same timers without a Turn. The superseded measurement tied their end to block start, which there fell just after the timer.
   - Each variant ran twice with each timing: early (Turn over before the timer) and late (submitted after it).
   - At message stop a completion row `✻ {pastVerb} for {seconds}s · done {clock}` replaces the spinner. Two Ctrl+C 0.38-0.39 s apart exit 0 and print a resume hint. The exit depends on that gap: the first press opens a double-press window, 800 ms by static reading (`chunk-9s2a9ah9.js`), and a later press arms it again instead of exiting. Only this gap was run here; C02 measures the window (`exit-paths.json` on `main`).
8. **Esc, late delta, second prompt.** [esc-interrupt-then-second-prompt-120x40](../../../fixtures/terminal/esc-interrupt-then-second-prompt-120x40.json), evidence `49c40550-cbd2-4c97-a0d6-2d23050ea865`.
   - Preconditions: Esc is pressed after the first delta, `Alpha` plus a line break.
   - Observed: the partial reply is committed as `● Alpha`, and `∷ Interrupted · What should Claude do instead?` replaces the spinner.
   - Observed: the composer keeps focus with its empty draft.
   - Observed: Esc closes the stream's connection. The mock had written 3 of the stream's 8 events (the reply has three deltas), so a late tick delivers nothing.
   - The second request's history contains the partial text `Alpha\n` as an assistant message. `[Request interrupted by user]\n` and the second prompt follow in one user message.
   - The second Turn shows a tip row, `  ⎿ ` and a no-break space before the tip text, under the spinner.
   - The effort row and `← for agents` follow the launch timer of entry 7: with Esc at 2.2 s they stay through Esc and the late tick and end at about 10 s. Two runs with each timing agreed.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
