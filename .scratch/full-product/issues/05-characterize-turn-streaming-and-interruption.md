# C05: Characterize Turn streaming and interruption

ID: C05

Status: ready-for-agent

Milestone: M0

Families: F05

Seams: S2, S3

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: 284630449fd9c4086bc951845389045381d7f1d5 for the entries below. Later entries: pending.

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Observe a partial Turn, interrupt it, then submit another.

- [x] Capture timing/order, terminal outcome, usage and late events with a controlled source. If output cannot be controlled, it is not a golden stream. The [mock provider](../../../tools/mock-provider/README.md) holds each stream and releases one SSE event per tick, or answers with an error status or a dropped connection. It logs every event it writes and any connection the client closes.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.
- [ ] Not yet measured: the stderr retry notice when stderr is a terminal, and errors and retries in interactive mode. Also open: interrupts before the first event, during a tool call or during a retry wait, Esc with a draft, thinking and tool-use blocks, the classic renderer, 80x24, and Windows Terminal itself.

### Probe conditions

All entries share these conditions, unless an entry says otherwise:

- The comparator binary's pin was checked before every run, after every interactive run and after the last probe.
- Profile, home, app data, `TEMP`, `TMP` and the workspace are new for each run. Home is the workspace's parent. The environment is built from scratch with a minimal `PATH`, `NO_COLOR=1`, telemetry, nonessential traffic and the autoupdater off, and the proxy variables at `127.0.0.1:9`.
- A dummy key is supplied, and the base URL points at the loopback mock. All Provider requests recorded went to the mock.
- Instruction-file discovery is off (`CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`) in every run. The probe root lies under the account's home directory. Without the flag, the comparator reads that home's `.claude` rules as an ancestor project's and sends them to the Provider. One early interactive run did so; its capture was deleted and every interactive run was repeated with the flag.
- Print mode: the comparator runs in its own hidden console with stdin, stdout and stderr piped and Ctrl+C processing enabled. Console control events come from a helper that attaches to that console.
- Interactive mode: [conpty-capture](../../../tools/conpty-capture/README.md) at 120x40, as in C02. Its `post` step sends the mock's ticks. A first launch completes onboarding and trust with a loopback responder on `127.0.0.1:9`, which answers the two reachability checks under a probe CA. The measured relaunch runs without a responder.
- Other probes on the machine also ran responders on `127.0.0.1:9`, so in print mode the proxy address was not reliably dead.
- Locations come from reading the bundled modules. REA process capture is unavailable on Windows (see C02), so runtime behavior comes from the runs.

### Entries

1. **stream-json, two deltas.** [stream-json-two-deltas](../../../fixtures/print/stream-json-two-deltas.json), evidence `c99d9a41-0780-4f29-80d4-bdf19d311a30`.
   - Invocation: `claude -p "Say hello." --output-format stream-json --verbose`, with stdin at EOF.
   - Preconditions: the mock releases seven events on separate ticks: message start, block start, two text deltas, block stop, message delta, message stop.
   - Observed: `system/init` at startup, before the request.
   - Observed: no record for a delta. The `assistant` record carries the whole block 2-3 ms after the block stops, with stop reason `null` and the message-start usage.
   - Observed: `result/success` 17-18 ms after message stop, then exit 0 with empty stderr. Lines are compact JSON terminated by LF.
   - Negative path: entries 3-6.
2. **Partial messages.** [stream-json-partial-messages](../../../fixtures/print/stream-json-partial-messages.json), evidence `2e7a46d2-feab-4f32-8439-2702cf62d5e5`.
   - Invocation: entry 1 plus `--include-partial-messages`.
   - Observed: `system/status` "requesting" before the request.
   - Observed: one `stream_event` per SSE event, within 0-2 ms of its tick. The `assistant` record comes just before the block-stop event. The result is unchanged from entry 1.
3. **Interrupting print mode.** [interrupt-held-stream](../../../fixtures/print/interrupt-held-stream.json), evidence `ed3230b9-97c7-4fc8-80a6-4852994d25cc`.
   - Preconditions: the mock sends message start 1.5 s after the request, then block start and the first delta 1 s apart, and holds the stream. The control event comes 1.5 s after the delta.
   - Ctrl+C, stream-json: within about 60 ms the comparator writes three records, then exits 0 with empty stderr.
     - An `assistant` record with the partial text and `"aborted": true`.
     - A `user` record with `[Request interrupted by user]`.
     - `result/error_during_execution` with `is_error` true and terminal reason `aborted_streaming`.
   - Ctrl+C, text output: stdout is exactly `Execution error` with no LF. The partial text is not printed. Exit 0.
   - Ctrl+Break: no record after `init`. Exit 0 about 60 ms later.
   - In all three cases the client closed the connection; the mock had written 3 of 7 events.
   - The profile's `.last-cleanup` depends on timing. Housekeeping writes it on a timer set for 5000 ms after start-up, and that timer does not keep the process alive. These runs exited 5.6-6.3 s after start and had the file. In a lifetime check (evidence `dc0617fe-acc0-42f9-8e80-a8582b08b607`), message start came 0.3 s after the request. Two runs per variant exited 4.4-4.5 s after start, without the file, and matched in everything else. The print fixtures list the file under `timingDependentAfterExit` and do not compare it.
4. **Retry before streaming.** [retry-before-stream](../../../fixtures/print/retry-before-stream.json), evidence `0d0dc3b6-5727-4cce-9055-bd377c35d067`.
   - Preconditions: the mock answers 529, 529, then success; or 500, 500, then success.
   - Observed: three requests to the same destination with identical bodies and headers. `X-Stainless-Retry-Count` stays `0`.
   - Observed: the waits are 500-625 ms and 1000-1250 ms.
   - Observed: stream-json reports `system/api_retry` before each wait (`max_retries` 10, error `overloaded` or `server_error`). Text output prints only the reply.
   - Both formats exit 0 with empty stderr.
5. **401 invalid key.** [invalid-key-401](../../../fixtures/print/invalid-key-401.json), evidence `119540f6-dea9-4ca4-9218-e8cc452cb8f6`.
   - **Not a no-retry error.** A single 401 is retried once (`api_retry` with error `authentication_failed`), and the Turn then succeeds with exit 0.
   - With a 401 on every attempt there are 11 requests. The waits double from 500 ms to a 32 s cap, plus up to 25%. That rule alone gives at least 159.5 s, and the runs exited 179-183 s after start, so the run takes about 3 minutes.
   - Text output then prints `Invalid API key · Fix external API key` and LF on stdout, with empty stderr, exit 1.
   - stream-json then ends with a synthetic `assistant` message and a result with `is_error` true and `api_error_status` 401, exit 1.
6. **Connection dropped mid-stream.** [connection-dropped-mid-stream](../../../fixtures/print/connection-dropped-mid-stream.json), evidence `0a931250-da9b-4d1f-8b9d-cbb8b38bd764`.
   - Preconditions: the mock closes the connection after HTTP 200 and either the first delta or message start.
   - Observed: one automatic retry after 500-625 ms (`api_retry` with status `null` and error `unknown`).
   - Observed: the partial text is discarded; only the second attempt's reply is printed. Usage and cost add both attempts. Exit 0, empty stderr.
7. **Interactive streaming, 120x40.** [stream-two-chunks-120x40](../../../fixtures/terminal/stream-two-chunks-120x40.json), evidence `a044a8ce-b9fa-4556-98e6-ff9c476a78c7`.
   - Invocation: `claude`, relaunched in a prepared profile. The prompt "Say hello." gets a reply of two deltas on separate ticks.
   - **The first chunk is not visible before the final one.** The reply is drawn only when its block stops, even when the first delta ends a line. Static reading agrees. The streaming preview needs reduced motion off and a build flag off. In this build the function that supplies the flag always returns true (`chunk-h49vmghb.js`), so the preview never shows. Only the default reduced-motion setting was run.
   - Spinner row: verb only until the first delta, then elapsed seconds and `↓ N tokens` (characters/4, rounded).
   - The effort row and `← for agents` disappear at block start. The footer shows `esc to interrupt` during the Turn. The title shows a spinner.
   - At message stop a completion row `✻ {pastVerb} for {seconds}s · done {clock}` replaces the spinner. Two Ctrl+C exit 0 and print a resume hint.
8. **Esc, late delta, second prompt.** [esc-interrupt-then-second-prompt-120x40](../../../fixtures/terminal/esc-interrupt-then-second-prompt-120x40.json), evidence `53f75c72-0d84-4bac-a09f-828cd4d54711`.
   - Preconditions: Esc is pressed after the first delta, `Alpha` plus a line break.
   - Observed: the partial reply is committed as `● Alpha`, and `∷ Interrupted · What should Claude do instead?` replaces the spinner.
   - Observed: the composer keeps focus with its empty draft.
   - Observed: the client closes the stream, so a late tick delivers nothing.
   - The second request's history contains the partial text `Alpha\n` as an assistant message. `[Request interrupted by user]\n` and the second prompt follow in one user message.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-06, integration under owner delegation: `w2/tip` (`1a6c29d`) was merged into `main` with `--no-ff` as `284630449fd9c4086bc951845389045381d7f1d5`, without conflict. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests.
  - Integrated: the entries above, with their 6 fixtures under `fixtures/print/` and 2 under `fixtures/terminal/`, and the mock provider's ticks, error statuses and dropped connections.
  - These record the comparator's behavior; they are not a Ryuzi delivery. The independent verifier confirmed all 8 at `30cb5ae`; the later fix `d040fb8` (notes and one timing rule) was checked by its author only (wave 2 report, outcome table).
  - Still open: the unchecked Measurement item above.
