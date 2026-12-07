# C05: Characterize Turn streaming and interruption

ID: C05

Status: ready-for-agent

Milestone: M0

Families: F05

Seams: S2, S3

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: 284630449fd9c4086bc951845389045381d7f1d5 for entries 1–8 below as first measured; c2c77408e606e8305430822966bba239f8f842c1 for their re-measurement; 7e7a4951ef405419cb2bc9853a3aa4380cb8e9fa for wave-3 entries 1–8; 3dbc9eaa57ea36e1749c273746d1bb39b54a0ba9 for wave-4 entries 1–8; 1dcc292f037a8e782a179bba8cf8385d2d809551 for wave-5 entries 1–8. Later entries: pending.

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Observe a partial Turn, interrupt it, then submit another.

- [x] Capture timing/order, terminal outcome, usage and late events with a controlled source. If output cannot be controlled, it is not a golden stream. The [mock provider](../../../tools/mock-provider/README.md) holds each stream and releases one SSE event per tick, or answers with an error status or a dropped connection. It logs every event it writes and any connection the client closes.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.
- [x] Wave 3: the stderr retry notice when stderr is a terminal, errors and retries in interactive mode, interrupts before the first event, during a tool call or during a retry wait, thinking and tool-use blocks, and 80x24. See [Wave 3](#wave-3).
- [x] Wave 4: 429 and `retry-after` before streaming, `retry-after` on 529 and 500, connection errors before any response, the dummy key form behind the helper model, the 400 fixture's submit timing, Esc with a draft and the classic renderer during a held stream. See [Wave 4](#wave-4).
- [x] Wave 5: `x-should-retry`, `anthropic-ratelimit-unified-*` headers in print and interactively, a TCP reset before the status line, `retry-after` above 60 s on a 529 and below the backoff, typing and Enter during a retry wait, Esc during a 401 retry, text-output interrupts before the first event and during a tool call, and `--include-partial-messages` with thinking and tool-use blocks. See [Wave 5](#wave-5).
- [ ] Wave 5 lists further open items under "Still open after wave 5". Windows Terminal itself moved to [P50](64-close-the-release-scope-against-evidence.md) on 2026-12-07, with conhost as the comparison terminal until then ([ADR 0001](../../../docs/adr/0001-parity-contract.md)).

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
- Every evidence ID in the entries below is new for this measurement, and no fixture cites an earlier capture. The superseded captures (`c99d9a41`, `2e7a46d2`, `ed3230b9`, `dc0617fe`, `0d0dc3b6`, `119540f6`, `0a931250`, `a044a8ce`, `53f75c72`) were redacted by the D9 pass of 2026-12-06 under [ADR 0011](../../../docs/adr/0011-tools-clearances-records-and-raw-captures.md), done under owner delegation and ratified at wave-3 integration: the account name, and in `a044a8ce` and `53f75c72` also the host name, were replaced, and each directory has a dated `REDACTIONS.md` listing the changes.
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

## Wave 3

Wave 3 measured the items left open after wave 1, against the same pinned comparator (Claude Code 2.1.337). The fixtures hold the full conditions and steps. Retry and resend behavior recorded here falls under [ADR 0009](../../../docs/adr/0009-retry-only-before-response-content.md) (D7): parity before response content, no re-send after content has streamed. A case that ADR does not name, such as the 400 fallback cascade, is fixed with the entry that implements it.

### Wave-3 probe conditions

These replace the wave-1 probe conditions for the entries below:

- Each run's workspace, home, profile (`CLAUDE_CONFIG_DIR`), app data, `TEMP` and `TMP` are new. They lie under a probe root on a different drive from the account's home, and `HOME` and `USERPROFILE` point at the run's home. Before each batch, no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` existed between the probe root and the drive root.
- Instruction-file discovery stays on: `CLAUDE_CODE_DISABLE_CLAUDE_MDS` is not set.
- The environment is built from scratch as in wave 1. The proxy variables point at a probe-owned port that logs and refuses every connection; no measured relaunch or print run connected to it. During each onboarding launch it answered only the two reachability checks and refused `downloads.claude.ai`.
- The mock is [mock-provider](../../../tools/mock-provider/README.md) at branch commit `7ae0e2a`. It now sends queued event scripts (`--queue-events`) only to requests for the target model, so the session-title request cannot consume them. conpty-capture was built outside the branch from the sources at commit `1a6c29d`. Each evidence README records both builds.
- Interactive cases use conpty-capture at 120x40 (entry 8: 80x24) with `WT_SESSION` set. A first launch completes onboarding and trust; the relaunch is measured. The session-title request (`claude-haiku-5-5`) is answered at once; plans apply to `claude-opus-5-5` requests only.
- Entry 3 runs `cmd.exe /d /c` on a batch file inside conpty-capture. The batch redirects stdout to a file, so stderr is the pseudo console.
- Print stream-json cases run in a hidden console, as in wave 1. A sampler records the comparator's descendant processes every 100 ms (in the re-measured tool cases about every 35 ms, with the first time each process was missing).
- Print interrupt timing is measured from the return of the helper's `GenerateConsoleCtrlEvent` call. The driver and the helper read the same `QueryPerformanceCounter` clock.
- Tool cases put a probe-local allow rule for exactly `Bash(ping -n 30 127.0.0.1)` and `Bash(echo c05w3-marker)` in the profile's `settings.json`. The comparator blocked `sleep 30` as a standalone sleep, so the long-running command is a 30 s loopback ping.
- Every case ran twice in fresh profiles; exploratory runs that refined the driver are not used as evidence. Credential Manager target names were compared before and after each run, and no run added or removed one.
- Timed rows: the effort notice and the footer suffix ` · ← for agents` show for about 10 s after the composer first draws (measured in C02 and C03), and the suffix only with an empty draft. The fixtures state this rule inline and mark the rows `{effortNotice}` and `{agentsSuffix}` in every step where either state can occur. In the re-measured interactive runs the notice was last seen 9.79-9.88 s and gone by 9.97-10.12 s after the composer's first frame (observations). The suffix went at the same frames, except in entry 4's runs, where it went at Esc because Esc puts the draft back. **Correction to wave-1 entry 7:** they do not disappear at block start. In held frames of entries 1 and 8, the two runs differed only in whether these rows were still shown.
- Timings are observations, given per run with their anchor, and are not compared. Where a rule exists (retry waits), the fixture states the rule and lists the observations beside it.

### Wave-3 entries

1. **Interactive retry before streaming, 120x40.** [retry-before-stream-120x40](../../../fixtures/terminal/retry-before-stream-120x40.json), evidence `7c232042-d492-45f3-ba1a-5ae072d02d63`.
   - Invocation: `claude`, relaunched; the prompt is "Say hello.".
   - Preconditions: the main request is answered 529, 529, then a held stream of two deltas.
   - Observed: the spinner row is drawn at submit, and `✻ API error · retrying in 1s · attempt 1/10` overwrites it after the first 529; no snapshot in these runs caught the spinner. The glyph is fixed while the title spinner turns.
   - Timing (observations, not compared): in the raw output the retry row came 41 and 35 ms after the spinner row and 27 and 20 ms after the first 529. The first snapshot after the 529 came 64 and 43 ms after it here and 86 ms after it in the verifier's run; that depends on the harness.
   - Observed: after the second 529 the row reads `retrying in 2s`, then `1s`, with `attempt 2/10`. At 0 it reads `retrying…`.
   - Static reading (`chunk-d6s07s7y.js`): the label is `API error` until attempt 3, then the formatted provider error (see entry 2).
   - Rule (as in wave-1 entry 4): the next request is due `min(500·2^(n−1), 32000)` ms plus 0-25 % after the n-th error, so 500-625 ms and then 1000-1250 ms. Observed from each 529 to the next request, including the client's scheduling time: 562 and 567 ms, then 1162 and 1209 ms. The three main requests have byte-identical bodies and headers.
   - Observed: during the waits the composer stays focused with its empty draft and drawn cursor, and the footer shows `esc to interrupt`. Once the retry is sent, the normal spinner returns, and the reply is drawn at block stop as in wave-1 entry 7.
   - Not measured: typing during a wait.
   - Negative path: entries 2 and 5.
2. **Interactive 400 and persistent 401, 120x40.** [error-400-120x40](../../../fixtures/terminal/error-400-120x40.json), evidence `443e9776-b1f4-4cb6-abbf-9b5de90c9273`; [error-401-120x40](../../../fixtures/terminal/error-401-120x40.json), evidence `b2536fc3-7e97-44eb-a910-b74caab29f98`.
   - 400 on every main request:
     - The client sends 8 main requests with no retry wait between them. Each request drops beta features (a fallback cascade); none is a retry of the one before. Observed, not compared: each left 2-38 ms after the previous 400, and first to last took 47 and 92 ms.
     - The spinner row drawn at submit stays until `∷ API Error: 400 mock-provider: invalid request` is drawn under the prompt row; the first snapshot in both runs still showed the spinner. Then the Turn ends: no spinner and no completion row. The composer is empty and focused, and the footer returns to idle. No retry row is drawn.
     - The session file ends with a synthetic assistant message (`isApiErrorMessage`).
   - 401 on every main request:
     - The retry row runs to `attempt 10/10`. Its label is `API error` for attempts 1-2 and `401 invalid x-api-key` from attempt 3.
     - The waits double from 500 ms up to a 32 s cap, each plus 0-25 %. There are 11 main requests. By the rule the ten waits add up to 159.5-199.4 s; first to last took 181.1 s in both runs and 179.9 s in a verifier's re-run.
     - Then `  ⎿  Invalid API key · Fix external API key` is drawn under the prompt. The composer is empty and shows the placeholder `Once fixed, resend your message`.
   - Both: the prompt stays in the transcript, two Ctrl+C exit 0, and every request went to the same destination.
3. **Print retry notice, stderr on a terminal.** [retry-notice-terminal-stderr](../../../fixtures/print/retry-notice-terminal-stderr.json), evidence `5d437463-f5b5-4284-8e18-85c590e08275` (re-measures `3e6199bf-56cb-4e15-a4f2-c02401047a4b` with the same results).
   - Invocation: `claude -p "Say hello." > file`, run by `cmd.exe` with stderr on the console.
   - 529, 529, then success: no notice is shown. stdout is `Hello world.` and LF, and the exit status is 0.
   - Static reading (`chunk-jweyq8hm.js`): a notice is written only when the time since the last non-retry event plus the next delay reaches 5000 ms. These two waits stay below that.
   - 529 three times: the third 529 ends the Turn; it is never retried (static: repeated-529 limit 3). `API Error: Repeated 529 Overloaded errors. …` goes to the redirected stdout and to the console, the exit status is 1, and three requests were sent.
   - 500 four times, then success: one console line, `API error · retrying in 5s · attempt 4 of 10`, 1-2 ms after the fourth 500 and before the fourth wait. stdout is `Hello world.` and LF, and the exit status is 0.
   - The waits follow the rule of entry 1; the fixture lists each run's gaps (559-627 ms after the first error, up to 4876 ms after the fourth). `.last-cleanup` is timing-dependent: the 500x4 runs (about 9 s) had it, the 529 runs (about 2.3 s) did not.
   - Negative path: with stderr piped (wave-1 entries 4 and 5), no notice is written.
4. **Interrupt before the first event.** [esc-before-first-event-120x40](../../../fixtures/terminal/esc-before-first-event-120x40.json), evidence `6a9f3d16-23ca-4746-9489-4c5397e71368`; [interrupt-before-first-event](../../../fixtures/print/interrupt-before-first-event.json), evidence `5e7877d0-51c4-4d69-8add-48cdcccbb50c`.
   - Interactive, Esc: the Turn is withdrawn, not interrupted.
     - The prompt row leaves the transcript and no `Interrupted` row is drawn. The prompt text returns to the composer as an editable draft.
     - The client closes the held connection after the key, before any event was written. Observed from the key's write: 112 ms in both runs, 86 and 101 ms in the verifier's runs.
     - Enter resubmits the draft. The new main request is byte-identical to the withdrawn one: the prompt appears once, with no marker.
   - Print stream-json, Ctrl+C:
     - Records: `system/init`, then a `user` record `[Request interrupted by user]`, then `result/error_during_execution` (`aborted_streaming`). There is no `assistant` record.
     - The comparator exits 0 with empty stderr. Observed from the control event: the `user` record after 6.2 and 5.9 ms, exit after 32.4 and 30.7 ms.
5. **Interrupt during a retry wait.** [esc-during-retry-wait-120x40](../../../fixtures/terminal/esc-during-retry-wait-120x40.json), evidence `d6407e41-aa8f-49d6-a3cf-2fe6d7abc973`; [interrupt-during-retry-wait](../../../fixtures/print/interrupt-during-retry-wait.json), evidence `87f6fad0-50d9-421f-a2ba-3e730f466a17`.
   - Preconditions: Esc or Ctrl+C comes during the second wait, 0.35-0.48 s after the second 529.
   - Interactive: the same withdrawal as entry 4. The retry row and the prompt row disappear, the pending retry is cancelled, and no third request is sent. The resubmitted request is byte-identical. During the first wait the `attempt 1/10` row replaces the spinner, as in entry 1.
   - Print stream-json: two `system/api_retry` records, then the same `user` record and `aborted_streaming` result as entry 4. Exit 0 with empty stderr; no third request. Observed from the control event: the `user` record after 18.2 and 20.7 ms, exit after 50.6 and 65.0 ms.
6. **Interrupt during a tool call.** [esc-during-tool-call-120x40](../../../fixtures/terminal/esc-during-tool-call-120x40.json), evidence `c4a4d416-cdab-4d5d-a9d3-040e56808e78`; [interrupt-during-tool-call](../../../fixtures/print/interrupt-during-tool-call.json), evidence `90461d06-3149-4ae2-bfe3-14f4660f8477`.
   - Preconditions: the reply is a Bash `tool_use` running `ping -n 30 127.0.0.1`, allowed by the probe-local rule. The key or control event comes while it runs: Esc about 7.4 s after the command row appears, Ctrl+C about 2.1 s after the `tool_use` record.
   - Interactive, while the command runs: ` · {seconds}s` is added to the description about 2.95 s after the command row, and ` ({seconds}s · {n} lines)` with a `(ctrl+b to run in background)` row about 3.4-3.5 s after it. The fixture marks these rows as timed.
   - Interactive, Esc:
     - The command's process tree ends at once. PING.EXE was last seen 105 and 97 ms and first missing 139 and 131 ms after the key.
     - The tool group becomes `No result recorded for 1 call` with the command, and `  ⎿  Interrupted · What should Claude do instead?` follows it. The prompt stays and the composer keeps focus.
     - No request is sent at Esc. The next prompt's request holds the `tool_use`, then a `tool_result` with `is_error` true and the comparator's rejection text, then `[Request interrupted by user for tool use]` and LF, then the new prompt. ping's partial output is not sent.
   - Print stream-json, Ctrl+C:
     - Records: `assistant` (`tool_use`), a `user` `tool_result` (the same rejection text, `tool_use_result` "User rejected tool use"), a `user` record `[Request interrupted by user for tool use]`, then `result/error_during_execution` (`aborted_tools`).
     - Exit 0 with empty stderr. Only one request was sent, and ping had ended when the exit was seen. The job's active-process count at that moment was 1 (the console host) here and 0 in the verifier's runs; it is timing-dependent and not compared. Observed from the control event: the `tool_result` after 17.0 and 18.0 ms, exit after 65.3 and 64.1 ms; ping last seen 23.9 and 43.3 ms, first missing 57.9 and 77.3 ms.
7. **Thinking and tool-use blocks.** [thinking-and-tool-blocks-120x40](../../../fixtures/terminal/thinking-and-tool-blocks-120x40.json), evidence `c5683a80-3145-4382-8ff3-ce216e4043a4`, timing evidence `133a55e3-7f2b-4e4f-b50d-34051c932a2f`; [stream-json-thinking-and-tool](../../../fixtures/print/stream-json-thinking-and-tool.json), evidence `511a528e-ceb1-40ac-bc24-4a7c5db85722`.
   - Interactive, thinking:
     - From the thinking block's start the spinner row adds ` · thinking` (`({seconds}s · thinking)`, then with the token count). Nothing is drawn in the transcript while the block streams. At its block stop, `Thinking for {seconds}s…` appears with the thinking text under it.
     - When the text block starts, the spinner row shows ` · thought for {seconds}s` instead of ` · thinking` for about 2 s (last seen 1.98-2.00 s, gone by 2.09-2.11 s), then neither.
     - When the text block stops, the group collapses to `Thought for {seconds}s` without its text, and the reply is drawn.
     - The next request carries the thinking block, with text and signature exactly as streamed.
   - Interactive, both: the spinner row's token count steps up to its new value over up to about 1.2 s after each event.
   - Interactive, tool use:
     - At message stop, the description is shown in its -ing form and the command runs. Observed, not compared: the follow-up request left 16-29 ms after message_stop across five runs.
     - The group collapses to `Ran 1 shell command` when the follow-up reply's block stops. The command's output is never drawn.
     - The follow-up request's `tool_result` holds the output with its trailing line break trimmed.
   - stream-json: one `assistant` record per content block, in block order, with no record per delta.
     - Thinking: a `system/thinking_tokens` record comes first, and the thinking record adds `thinking_display` and `thinking_duration_ms`.
     - Tool use: a `user` `tool_result` record with the permission decision, then the follow-up's text, then `result/success` with `num_turns` 2.
8. **Interactive streaming, 80x24.** [stream-and-esc-80x24](../../../fixtures/terminal/stream-and-esc-80x24.json), evidence `8dff0b7a-1eec-40d2-b324-12552ab19fb5`.
   - Invocation: `claude` at 80x24. The prompts are "Say hello." (two deltas), "First prompt." (Esc after the first delta `Alpha` and LF), then "Second prompt.".
   - Observed: the layout matches 120x40 on 24 rows, and the replies are drawn only at block stop.
   - Observed: Esc commits `● Alpha` and the `∷ Interrupted` row. The client closes the stream about 0.1 s after the key, and the late tick writes nothing. The close came 79 and 103 ms after the key's write (clocks aligned by one sync tick at the start of the relaunch) and 84 and 108 ms after the last frame before the key.
   - The effort notice is on row 19 at this size (`{padTo78}◐ medium · /effort`).
   - Observed: the third request's history holds the partial `Alpha` and LF, then `[Request interrupted by user]` and LF, then the second prompt.
   - Observed: the fullscreen view scrolls once the transcript no longer fits, moving the header off the top. Nothing reaches the scrollback.

### Wave-3 corrections after review

An independent verifier rejected six wave-3 fixtures at `4ad9471`. Each rejected case ran again, twice, under the wave-3 probe conditions. The new runs agreed with each other and with the verifier's observations, so the fixtures were corrected; none is blocked.

- Print interrupts (entries 4-6): the timings were measured from the helper's launch, about 75 ms before the control event. They are now measured from the event (see the probe conditions) and given per run as observations. Records, key orders, stderr, exit status and files were unchanged.
- Esc before the first event and during a retry wait: row 35 of the resubmit step is `{effortNotice}`. Whether the notice still shows there depends on how soon after the composer's first frame the resubmit comes; it showed in the verifier's runs and in the new retry-wait runs. The close delay and the first wait are observations beside the rule, not ranges.
- Esc during a tool call: Esc came about 7.4 s after the command row (the fixture had said about 3 s). The elapsed suffix, the line-count suffix and the `ctrl+b` row are timed, and the Esc step's row 35 and footer suffix are placeholders. ping's end is bounded by its last sighting and first absence, measured from the key.
- Thinking and tool-use blocks: the ` · thought for {seconds}s` suffix and the token counts are timed (timing evidence `133a55e3-7f2b-4e4f-b50d-34051c932a2f`).
- All wave-3 fixtures: observed two-run ranges are now rules plus per-run observations. The timed-row rule is stated inline, with C03's evidence ID, instead of linking a C03 fixture that this branch does not contain. The 80x24 fixture names row 19. The retry-before-stream note no longer says that no spinner is drawn. Close times have one anchor, the key's write, with the frame-based figure beside it.
- Superseded evidence: `559f6394-079e-443b-92f8-7287637d31db`, `4b080b70-3047-4bee-a580-e83675c7100f`, `09b428ea-9ee6-4c2b-8ef5-9d7109657b1e`, `3e6199bf-56cb-4e15-a4f2-c02401047a4b`, `cb1e421b-1c16-4011-9f88-98ae629203c2`, `0a1982e9-0b85-4490-a4ce-973338ff54ee` and `c2a21a21-bc86-4bbd-a89d-b10451d97b5d`. They stay in place. `3e6199bf…`, `4b080b70…` and `559f6394…` have no `REDACTIONS.md`: they hold no account name, host name or home path, so [ADR 0011](../../../docs/adr/0011-tools-clearances-records-and-raw-captures.md) (D9) requires no change to them (wave 3 report, finding 9). Every new evidence directory has a `REDACTIONS.md`.

A second review at `731caa9` rejected no fixture and raised hygiene points. They were fixed from the existing evidence, with no new probe:

- Entry 7: ` · thinking` appears from the thinking block's start, as the fixture says. The entry had said block stop.
- Timings that were stated as facts are now observations with their anchor, marked not compared: the first snapshot after the first 529 (entry 1), the 400 error row and the cascade (entry 2), and the job's active-process count when the print tool interrupt's exit was seen (entry 6). Re-reading the 400 captures showed that the first snapshot of both runs still held the spinner row and that the cascade took 47 and 92 ms; the fixture had said that no spinner was captured and about 50 ms.
- Entries 4 and 5: the fixtures now state when the first prompt is submitted and how the resubmitted stream's ticks are spaced. message_stop therefore comes more than 10 s after the composer's first frame (27.5 and 23.0 s in the runs), so the footer without `{agentsSuffix}` and a blank row 35 hold at that step. The per-fixture timed-row observations were corrected: entry 5's runs last showed the notice at 9.79 and 9.81 s, and in entry 4's runs the suffix went at Esc.
- [ADR 0011](../../../docs/adr/0011-tools-clearances-records-and-raw-captures.md) settles D9. `3e6199bf…`, `4b080b70…` and `559f6394…` still have no `REDACTIONS.md`, because nothing in them needed replacing, and were not touched.

Still open after wave 3: Esc with a draft, the classic renderer, Windows Terminal itself, 429 and `retry-after`, typing during a retry wait, Esc during a 401 retry, text-output interrupts before the first event or during a tool call, `--include-partial-messages` with thinking and tool blocks, and a tool that ignores termination.

## Wave 4

Wave 4 measured 429 and `retry-after` and connection errors before any response, against the same pinned comparator (Claude Code 2.1.337), and stated two things the wave-3 fixtures left implicit. [ADR 0009](../../../docs/adr/0009-retry-only-before-response-content.md) (D7) names 429 and connection errors among the failures before response content where Ryuzi matches the comparator, and left them and `retry-after` unmeasured. The entries below supply that measurement; they do not amend the ADR.

### Wave-4 probe conditions

- Each run's workspace, home, profile (`CLAUDE_CONFIG_DIR`), app data, `TEMP` and `TMP` are new. They lie under a probe root on a different drive from the account's home, and `HOME` and `USERPROFILE` point at the run's home. Before each run the driver confirmed that no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` exists between the workspace and the drive root. Instruction-file discovery stays on.
- The environment is built from scratch as in wave 3, with `ProgramFiles` unset. The key is `sk-ant-api03-{80 hex}-c05w4AA`; `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_SMALL_FAST_MODEL` and `ANTHROPIC_DEFAULT_HAIKU_MODEL` are unset, so the session-title request goes to `claude-haiku-5-5` (entry 1).
- The proxy variables point at the probe's own port, `127.0.0.1:19140`, held for the whole session. It refuses every connection, except during interactive first launches, where it answers the two reachability checks under a probe CA. It logged no connection during any print run or measured relaunch.
- The mock is [mock-provider](../../../tools/mock-provider/README.md) as changed on this branch (entry 3), and conpty-capture comes from `main`'s sources at `03a8f84`; both were built outside the repository.
- Print cases run in a hidden console inside a job object. stdin carries `Say hello.` and LF, then closes; stdout and stderr are piped.
- Interactive cases use conpty-capture at 120x40 with `WT_SESSION` set. A first launch completes onboarding and trust; the relaunch is measured. Times are measured from the composer's first frame (the first output chunk that draws `❯`), and mock times are aligned to the capture clock by a sync tick.
- Every case ran twice in fresh profiles, and the two runs agreed. The pin was checked before and after each run and each session. Credential Manager target names were compared before and after each run and session, and every snapshot parsed: 41 targets before and after, none added or removed.
- Each evidence directory has a `README.md` and a `REDACTIONS.md`. The interactive captures held the host name in profile files the comparator writes (`.claude.json`, `sessions/*.json`); it was replaced with `<host>`. No capture held the account name, the home path or real-profile content.

### Wave-4 entries

1. **Key form and the helper model** (wave 3 report, finding 4). The ten terminal fixtures `error-400`, `error-401`, `esc-before-first-event`, `esc-during-retry-wait`, `esc-during-tool-call`, `esc-interrupt-then-second-prompt`, `retry-before-stream-120x40`, `stream-and-esc-80x24`, `stream-two-chunks` and `thinking-and-tool-blocks` now state the key form and the helper rule. Evidence: their existing IDs for the key forms they used; the negative path below, evidence `d37f9dc5-67fe-4f41-acc0-255615705ad2` (measured in the correction round).
   - Invocation and mode: the interactive relaunches of those fixtures.
   - Read from the drivers: the eight wave-3 fixtures used a random `sk-ant-api03-{80 hex}-c05w3AA`, and the two re-verification fixtures used a fixed key that starts `sk-ant-api03-`. None set `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_SMALL_FAST_MODEL` or `ANTHROPIC_DEFAULT_HAIKU_MODEL`.
   - Observed in their request logs: every `claude-haiku-5-5` request was the session-naming request, one per submitted prompt.
   - Rule (static, `chunk-48dbct1s.js` and `chunk-gx03qqms.js`; the session-title request is a helper query, and helper queries take the helper model):
     - `ANTHROPIC_SMALL_FAST_MODEL` names the helper model if set.
     - Otherwise `ANTHROPIC_DEFAULT_HAIKU_MODEL` names it if set, whatever the key form or base URL.
     - Otherwise, for the first-party provider, helper requests go to `claude-haiku-5-5` when the base URL is Anthropic's, or when `ANTHROPIC_AUTH_TOKEN` is unset and the key (not a `/login` managed key) starts `sk-ant-` with `api` as its 8th-10th characters.
     - In every other case they go to the main model.
   - Negative path, measured in evidence `d37f9dc5-67fe-4f41-acc0-255615705ad2`: interactive relaunches at 120x40 under the wave-4 probe conditions, two runs per case, each submitting `Say hello.`. The mock answered the first two `claude-opus-5-5` requests with `Main one.` and `Main two.`.
     - Key `probe-{80 hex}-c05w4fx`, with no `ANTHROPIC_AUTH_TOKEN`: the session-title request and the main request both went to `claude-opus-5-5`. The title request came first and took `Main one.`, so the screen showed `● Main two.`. A verifier's run with another key of this kind showed the same.
     - The same key form with `ANTHROPIC_DEFAULT_HAIKU_MODEL=claude-probe-helper`: the session-title request went to `claude-probe-helper`, and the main request took `Main one.` (`● Main one.` on screen).
     - Not measured: `ANTHROPIC_AUTH_TOKEN` set, and `ANTHROPIC_SMALL_FAST_MODEL`.
2. **Submit timing of the 400 fixture** (wave 3 report, finding 7). [error-400-120x40](../../../fixtures/terminal/error-400-120x40.json), evidence `443e9776-b1f4-4cb6-abbf-9b5de90c9273`, read from its captures; nothing was re-measured.
   - Observed: the prompt is typed 2.42 s after the composer's first frame and Enter is written at 2.84 s in both runs (2.841 and 2.844 s).
   - Observed: the "2 s more" snapshot comes at 6.98 and 6.96 s and the first Ctrl+C at 6.98 and 6.97 s, all before the effort notice and the footer suffix expire about 10 s after that frame. Both rows still showed in those steps in both runs.
3. **Mock provider: response headers and a close before the status line.** [tools/mock-provider](../../../tools/mock-provider/README.md), starting from `main`'s copy.
   - Status plans take headers: `status:CODE[;NAME=VALUE]...`, for example `status:429;retry-after=2`. The headers go after `request-id` and before `content-length`. Names are letters, digits and `-`; values cannot hold CR or LF.
   - New `close` plan: the mock reads the request and closes the connection without writing a byte. It logs `dropped` with `eventsWritten` 0 and response status 0.
   - Limit: the close is orderly (FIN). `TcpStream::set_linger` is unstable on the pinned toolchain, so the mock cannot send a reset (RST).
   - Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and 12/12 tests pass in the package. The new tests cover header parsing, header order on the wire and the close plan.
4. **429 before streaming, print.** [rate-limit-429](../../../fixtures/print/rate-limit-429.json), evidence `61f7fc77-199f-4dcd-a337-7e5de57d26a9`.
   - Invocation: `claude -p`, with stdin `Say hello.`, in text output and with `--output-format stream-json --verbose`.
   - Preconditions: the main request is answered at once with 429 (`rate_limit_error`), with no extra header, `retry-after: 2`, `retry-after-ms: 3000` or `retry-after: 61`, and then a reply. A fifth plan answers 429 twelve times.
   - Observed: a 429 is retried like a 529 or 500. Every attempt goes to the same destination with byte-identical requests and `X-Stainless-Retry-Count` 0. The wait follows `min(500·2^(n−1), 32000)` ms plus 0-25 %, with `max_retries` 10. Each stream-json `system/api_retry` record carries `error_status` 429 and `error` `rate_limit`. Text mode writes no retry notice to the piped stderr. After a successful retry the exit status is 0 and stderr is empty.
   - `retry-after: 2`: each wait is 2.0-2.5 s. Gaps were 2035-2476 ms; announced delays were 2230-2389 ms.
   - `retry-after-ms: 3000` is ignored, and the waits follow the backoff: 522-621 ms, then 1014-1244 ms.
   - Negative path, `retry-after: 61`: no retry. After one request, `API Error: Request rejected (429) · mock-provider: rate limited` goes to stdout and the exit status is 1. stream-json writes `system/init`, a synthetic `assistant` record (`<synthetic>`, `error` `rate_limit`, `api_error_status` 429), then a result with `is_error` true and `terminal_reason` `api_error`. Observed, not compared: the process exited within a second of start, at 0.59-0.80 s in this wave's four runs and at 0.51 and 0.56 s in a verifier's runs; the fixture lists these as `observedExitMs`.
   - Negative path, persistent 429: 11 requests, with the last waits at 32-40 s, then the same error and exit 1. By the rule the ten waits add up to 159.5-199.4 s, and a run adds the client's start-up and scheduling time to that. Observed, not compared: exit 172-180 s after start in this wave's four runs and 181.7 s in a verifier's run.
5. **429 interactively, 120x40.** [rate-limit-429-120x40](../../../fixtures/terminal/rate-limit-429-120x40.json), evidence `ac5ac1f4-8c3f-48d1-8348-ae25c4bef035` (re-measured in the correction round; it supersedes `a6fcd687-904a-4ecf-bfe5-a2bdb8fff739`).
   - Invocation: `claude`, relaunched. The prompt `Say hello.` is submitted (Enter written) 2.86-2.91 s after the composer's first frame.
   - Preconditions: the main request is answered 429 twice without `retry-after`, 429 twice with `retry-after: 2`, or 429 four times, and then a reply.
   - Observed: `✻ API error · retrying in 1s · attempt 1/10` overwrites the spinner row on row 34. The row counts down for each attempt. The composer keeps focus, and the footer shows `esc to interrupt`. Observed, not compared: the row was drawn 165-210 ms after Enter and 24-80 ms after the first 429 in the six runs.
   - With `retry-after: 2`, the countdown starts at 3s, or at 2s when less than 2 s remain at the first redraw. The row has no other mark of the header. By the rule each of the two waits is 2.0-2.5 s instead of 0.5-0.625 s and 1.0-1.25 s. Observed, not compared: the reply came 4.60-4.82 s after Enter with the header, 1.94-1.97 s without it, and 8.17-9.07 s after four 429s, in two runs each.
   - From attempt 3 the label is the formatted provider error: `✻ 429 mock-provider: rate limited · retrying in {n}s · attempt 3/10`.
   - Then the reply is drawn and the completion row follows, as in wave-3 entry 1. Two Ctrl+C exit with status 0.
   - Static (`chunk-d6s07s7y.js`, `chunk-1b4j8rqh.js`): with `anthropic-ratelimit-unified-*` headers the label is `{limit type} reached` from attempt 1. Not measured.
6. **Connection errors before any response.** Print: [connection-error-before-response](../../../fixtures/print/connection-error-before-response.json), evidence `134efd8f-7755-4aa3-a5cc-6e390e701459`. Interactive: [connection-error-120x40](../../../fixtures/terminal/connection-error-120x40.json), evidence `3ef0a7fe-b8a1-4aa2-a8af-bfcf84e01368` (re-measured in the correction round; it supersedes `6873e1d5-8249-41d7-aaa7-9cbc499af080`).
   - Preconditions, refused: the base URL is a closed loopback port outside 19000-19999, in the interactive first launch as well as the relaunch; no mock runs. The driver's own 1 s connect timed out before and after each run, so no listener accepted.
   - Preconditions, close: the mock reads each request and closes the connection before the status line, with FIN.
   - Observed, print: both are retried 10 times with the backoff rule, and the Turn fails after 11 attempts. By the rule the ten waits add up to 159.5-199.4 s, and a run adds the client's start-up, scheduling and connection time; observed, not compared: exit 169.5-189.0 s after start in this wave's eight print runs (the fixture's `observedExitMs`).
     - Refused: `API Error: Connection refused — a firewall or proxy may be blocking it (ECONNREFUSED)`. By the stream-json record times, retries 1-9 each failed within 3-7 ms of their due time, and the first attempt failed 44-65 ms after `system/init`.
     - Close: `API Error: Connection dropped (ECONNRESET). Check the gateway set in ANTHROPIC_BASE_URL, then try again.`
     - Both write the message on stdout, exit 1 and leave stderr empty. In stream-json, `api_retry` records carry `error_status` null and `error` `unknown`, and the synthetic `assistant` record carries `error` `server_error` and `api_error` `connection_failed`.
   - Observed, close: the 11 requests have byte-identical bodies and `X-Stainless-Retry-Count` 0. The first request sends `Connection: keep-alive`; the retries omit it.
   - Observed, interactive refused: the label is the formatted error from attempt 1, because `ECONNREFUSED` counts as network down (static, `chunk-1b4j8rqh.js`).
   - Observed, interactive close: the label is `API error` for attempts 1-2 and `Connection dropped (ECONNRESET)` from attempt 3.
   - Observed, interactive, both: after the 11th failure `∷ API Error: …` appears on row 8. By the rule the ten waits add up to 159.5-199.4 s, plus the client's scheduling and connection time; observed, not compared: the row came 173.2-185.0 s after Enter in this round's four runs and 185.9 s after it in a verifier's run. The composer shows the placeholder `Resend your message to try again`. The session file ends with a synthetic assistant message (`isApiErrorMessage`, `apiError` `connection_failed`). Two Ctrl+C exit with status 0.
   - Not covered: a TCP reset, DNS and TLS failures, and recovery on a later attempt.
7. **`retry-after` on 529 and 500, print.** [retry-after-529-500](../../../fixtures/print/retry-after-529-500.json), evidence `3152df38-b23c-42bb-bd0e-3a7f0377df45`.
   - Invocation: as in entry 4. Preconditions: two 529s or two 500s with `retry-after: 2`, then a reply, or 500 with `retry-after: 61`.
   - Observed: the header replaces the ADR 0009 backoff when it asks for longer. Both waits were 2.0-2.5 s instead of 0.5-0.625 s and 1.0-1.25 s: gaps 2011-2485 ms, announced delays 2003-2415 ms.
   - Static (`qF` in `chunk-0efmjznq.js`): the wait is `max(retry-after·(1 + 0–25 %), backoff)`. The case where the backoff is the longer one was not measured.
   - Negative path: `retry-after: 61` on a 500 ends the Turn after one request, as for 429. The message, `API Error: 500 Internal server error. … check your inference gateway (127.0.0.1:{port}).`, names the base URL's host and port. Exit 1.
   - For ADR 0009: its delay rule holds only when no `retry-after` is sent. A shorter header leaves it in force (static), a longer one lengthens the wait, and one above 60 s ends the Turn.
8. **Esc with a draft, and the classic renderer during a held stream** (measured in the correction round). [esc-with-draft-120x40](../../../fixtures/terminal/esc-with-draft-120x40.json) and [classic-stream-and-esc-120x40](../../../fixtures/terminal/classic-stream-and-esc-120x40.json), evidence `8ab89abf-1c41-46a3-bcba-01f807b40634`.
   - Invocation: `claude`, relaunched, at 120x40, under the wave-4 probe conditions. The mock holds each `claude-opus-5-5` stream and releases one event per tick (`--manual-ticks`). The first reply is `Alpha\nBravo\nCharlie.` (eight events), the second `Second answer.`. The first prompt is submitted 13.9-14.0 s after the composer's first frame, after the effort notice and the footer suffix have expired.
   - Esc with a draft: after `Alpha\n` arrives, `Draft text` is typed without Enter, then Esc.
     - While the Turn runs with the draft in the composer, the footer leaves out ` · esc to interrupt`. The drawn cursor follows the draft (row 37, column 12).
     - Esc interrupts the Turn as with an empty draft. `● Alpha` is committed, `∷ Interrupted · What should Claude do instead?` follows, and the client closes the connection after 3 of 8 events. The draft stays in the composer, neither cleared nor submitted.
     - The next Enter submits the draft. The second request carries the assistant text `Alpha\n`, then a user message with `[Request interrupted by user]\n` and `Draft text`.
   - Classic renderer: `settings.json` holds `"tui": "default"` (the state `/tui classic` leaves) before the relaunch, which then runs on the main screen and never enters the alternate screen.
     - The composer follows the content: rows 5-8 before the first prompt, rows 9-12 while it runs, below the interruption row after Esc.
     - As in the fullscreen renderer, the reply is not drawn while its block streams. After `Alpha\n` and `Bravo\n` only the spinner row changes (`↓ 2 tokens`, then `↓ 3 tokens`).
     - Esc commits `● Alpha` / `  Bravo` and the interruption row, and the client closes the connection after 4 of 8 events. The second request carries `Alpha\nBravo\n`.
     - After exit the transcript and the resume hint stay on the main screen.
   - Both: a late tick after Esc writes nothing. Two Ctrl+C exit with status 0. Two runs per case agreed on every row of every snapshot, the title, the drawn cursor and the requests.
   - Not covered: Esc with a draft before the first event, during a retry wait or during a tool call; a draft typed before the timed rows expire; the classic renderer at other sizes, with scrollback, with errors and retries, or switched by `/tui classic` in the same session.

### Wave-4 corrections after review

An independent verifier rejected two wave-4 fixtures at `ccaeb93` and raised hygiene points. Both rejected cases ran again under the wave-4 probe conditions: six 429 runs (two per variant) and four connection-error runs (two per variant), in fresh profiles. The new runs agreed with each other and with the verifier's observations, so both fixtures were corrected and regenerated from the new captures; neither is blocked.

- [rate-limit-429-120x40](../../../fixtures/terminal/rate-limit-429-120x40.json) and [connection-error-120x40](../../../fixtures/terminal/connection-error-120x40.json): `expected.files.profile` now lists the empty directory `projects/{projectKey}/memory/`, which every relaunch added in the new runs, in the verifier's runs and in the superseded captures. Backups of `.claude.json` are stated as a rule and not compared. A write adds `backups/.claude.json.backup.{epochMs}` when the newest backup is at least 60 s old, and keeps five (static, `chunk-48dbct1s.js`). The new relaunches began 62-132 s after their first launch and added one to three; the superseded ones began 0.3-33 s after it and added none to two.
- The 429 fixture's conditions no longer mention a closed port or a refused variant, which belong to the connection-error fixture. The connection-error fixture's refused variant now says that its first launch also used the closed port, with no mock.
- Every row, title, drawn cursor and exit status of both fixtures was checked against each new run's snapshots. Timings are given per run as observations beside the rules.
- Entry 1 states the helper rule as the code has it: `ANTHROPIC_DEFAULT_HAIKU_MODEL`, if set, names the helper model whatever the key form or base URL. The negative path is measured (evidence `d37f9dc5-67fe-4f41-acc0-255615705ad2`) instead of static only.
- Entries 4 and 6 give the backoff rule (ten waits, 159.5-199.4 s) and mark measured totals as observations from a stated number of runs.
- Entry 8 is measured (evidence `8ab89abf-1c41-46a3-bcba-01f807b40634`, two new fixtures) instead of left without a specific blocker.
- [error-401-120x40](../../../fixtures/terminal/error-401-120x40.json): the final-step note names the code points after the two spaces: U+23BF, U+0020 and U+00A0 (read from evidence `b2536fc3-7e97-44eb-a910-b74caab29f98`).
- Superseded evidence: `a6fcd687-904a-4ecf-bfe5-a2bdb8fff739` and `6873e1d5-8249-41d7-aaa7-9cbc499af080`. They stay in place, unchanged.
- The pin was checked before and after both correction sessions. Credential Manager target names were compared before and after each session and each run: 41 targets before and after each session, and no run added or removed one. The four new evidence directories (`ac5ac1f4…`, `3ef0a7fe…`, `d37f9dc5…`, `8ab89abf…`) each have a `README.md` and a `REDACTIONS.md`.

### Still open after wave 4

Windows Terminal itself, typing during a retry wait, Esc during a 401 retry, text-output interrupts before the first event or during a tool call, `--include-partial-messages` with thinking and tool blocks, a tool that ignores termination, `x-should-retry`, `anthropic-ratelimit-*` headers, a TCP reset before the status line, `retry-after` above 60 s on a 529, and `retry-after` at attempts where the backoff is longer.

## Wave 5

Wave 5 measured the open items of wave 4 except Windows Terminal itself (moved to [P50](64-close-the-release-scope-against-evidence.md)) and a tool that ignores termination, against the same pinned comparator (Claude Code 2.1.337). [ADR 0009](../../../docs/adr/0009-retry-only-before-response-content.md) (D7) settles retries before response content; these entries add inputs it left unmeasured and do not amend it.

### Wave-5 probe conditions

- Each run's workspace, home, profile (`CLAUDE_CONFIG_DIR`), app data, `TEMP` and `TMP` are new. They lie under a probe root on a different drive from the account's home, and `HOME` and `USERPROFILE` point at the run's home. Before each batch and each run the driver confirmed that no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` exists between the workspace and the drive root. Instruction-file discovery stays on.
- The environment is built from scratch as in wave 4, with `ProgramFiles` unset. The key is `sk-ant-api03-{80 hex}-c05w5AA`; `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_SMALL_FAST_MODEL` and `ANTHROPIC_DEFAULT_HAIKU_MODEL` are unset, so the session-title request goes to `claude-haiku-5-5` (wave-4 entry 1).
- The proxy variables point at the node's assigned port, `127.0.0.1:19120`, held by the probe for the whole session. It refuses every connection, except during interactive first launches, where it answers the two reachability checks under a probe CA. It logged no connection during any print run or measured relaunch.
- The mock is [mock-provider](../../../tools/mock-provider/README.md) as changed on this branch (entry 3), and conpty-capture comes from `main`'s sources at `60fc892`; both were built outside the repository.
- Print cases run in a hidden console inside a job object, with stdout and stderr piped. In entries 1-4 stdin carries `Say hello.` and LF, then closes; in entries 7 and 8 the prompt is an argument and stdin is at EOF.
- Interactive cases use conpty-capture at 120x40 with `WT_SESSION` set. A first launch completes onboarding and trust; the relaunch is measured. The prompt `Say hello.` is typed 13.42-13.49 s after the composer's first frame, after the effort notice and the footer suffix have expired, and Enter follows 420-430 ms later. Times are measured from the composer's first frame, and mock times are aligned to the capture clock by a sync tick. Relaunches ran up to five at a time and started 51-91 s after their own first launch.
- Every case ran twice in fresh profiles, and the two runs agreed; the 500 `x-should-retry: false` text case ran three times (its first run was a one-case session that checked the driver). Print runs were compared on stdout or record order and content, stderr, exit status, requests and responses; interactive runs on every listed row, title, drawn cursor, request sequence and exit status, and they differ only in which transient states the snapshots caught. Timings are observations, given per run in the fixtures and here as minimum-maximum with their evidence ID; they are not compared. A gap runs from the end of one response to the next request on the mock's clock, so it adds the client's scheduling time to the wait. Print runs ran up to eight at a time, and the four late-529 print runs of entry 4 ran in the interactive session beside the relaunches; this affects only the millisecond figures.
- The pin was checked before and after each run and each of the three sessions. Credential Manager target names were compared before and after each run and session, and every snapshot parsed: 41 targets before and after each session, none added or removed by any run.
- Each evidence directory has a `README.md` and a `REDACTIONS.md`. The interactive captures held the host name in profile files the comparator writes (`.claude.json`, `sessions/*.json`, `sessions/*.key`); it was replaced with `<host>`. The driver summaries of the queued-script print cases held the account name in the scripts' path among the mock's arguments; it was replaced with `<user>`. No capture held real-profile content.

### Wave-5 entries

1. **`x-should-retry`, print.** [x-should-retry](../../../fixtures/print/x-should-retry.json), evidence `9930ffde-18f1-41c8-a7ac-877ec4171bf4`.
   - Invocation: `claude -p`, with stdin `Say hello.`, in text output and with `--output-format stream-json --verbose`.
   - Preconditions: the main request is answered at once with 500 or 529 and `x-should-retry: false`, or with 400 and `x-should-retry: true`, then a reply. Controls: 400 without the header, then a reply. Persistent forms: 400 twenty times, with and without the header.
   - Observed, `false` on 500 and 529: one request, no wait and no `api_retry` record; exit 1 with empty stderr. Text output prints the status message, `API Error: 500 Internal server error. This is a server-side issue, usually temporary — try again in a moment. If it persists, check your inference gateway (127.0.0.1:{mockPort}).`, or the same form for `529 Overloaded`. stream-json writes `system/init`, a synthetic `assistant` record and an `is_error` result. Without the header both statuses are retried (entry 4). Observed exit 518-657 ms after start in the nine runs.
   - Observed, 400 then a reply, with or without `x-should-retry: true`: two requests, exit 0, `Hello world.`. The second request is not a retry: it follows the 400 with no retry wait, `X-Stainless-Retry-Count` 0 and one beta fewer, the first step of the 400 fallback ([error-400-120x40](../../../fixtures/terminal/error-400-120x40.json)). Observed gap, evidence `9930ffde-…`: 4-7 ms (eight runs; not compared).
   - Observed, persistent 400 with `x-should-retry: true`: 16 requests. Requests 1-6 are the print-mode fallback, back to back with no retry wait; requests 7-16 retry the last form 10 times with the backoff rule, byte-identical with `X-Stainless-Retry-Count` 0. Then `API Error: 400 mock-provider: invalid request` and exit 1; stream-json `api_retry` records carry `error_status` 400 and `error` `unknown`. Observed gaps, evidence `9930ffde-…`: requests 1-6 2-12 ms (eight runs, with and without the header), retry 1 523-597 ms, retry 2 1075-1144 ms, retry 3 2062-2395 ms, retry 4 4005-4707 ms, retry 5 8457-9558 ms, retry 6 17087-18854 ms, retries 7-10 32047-39578 ms; exit 173.4-183.8 s after start in four runs.
   - Negative path, persistent 400 without the header: the six fallback requests, then the same message and exit 1 with no retry; exit 591-664 ms after start.
   - Static (`p$i` in `chunk-apeq4vjx.js`): for a 429 or 529, `x-should-retry: false` stops retries before the status rules; `x-should-retry: true` retries any status while the session does not use a claude.ai subscription login (not measured: no Claude subscription is used by this project).
2. **`anthropic-ratelimit-unified-*` on a 429.** Print: [rate-limit-unified-429](../../../fixtures/print/rate-limit-unified-429.json), evidence `fec2f29f-ec8a-42e4-aee8-b94e51a6fab8`. Interactive: [rate-limit-unified-429-120x40](../../../fixtures/terminal/rate-limit-unified-429-120x40.json), evidence `7b6ae6cf-5760-4be1-8d81-27e7832f6548`.
   - Preconditions: each main request is answered 429 (`rate_limit_error`) with `anthropic-ratelimit-unified-status: rejected`, `anthropic-ratelimit-unified-reset: {resetEpoch}` (a Unix time 1-2 hours ahead, at 7:00 local time) and `anthropic-ratelimit-unified-representative-claim: five_hour`; no `retry-after` or `x-should-retry`. Plans: two (print) or three (interactive) such 429s, then a reply; or twelve 429s.
   - Observed, print: the headers change nothing. The 429s are retried with the backoff rule, every attempt is byte-identical, `api_retry` records carry `error_status` 429 and `error` `rate_limit`, stderr stays empty and no record names the limit type or the reset time. Observed gaps: 555-635 ms, then 1042-1229 ms (eight runs). Persistent: 10 retries (11 requests), then `API Error: Request rejected (429) · mock-provider: rate limited` and exit 1, as without the headers; exit 173.0-185.5 s after start in four runs.
   - Observed, interactive: from attempt 1 the retry row reads `✻ 5-hour limit reached · retrying in {n}s (7am) · attempt {k}/10`. The limit type replaces `API error`, the reset time follows the countdown in parentheses, and the label stays the same at every attempt, also from attempt 3, where a 429 without the headers shows the formatted provider error. The composer keeps focus and the footer shows `esc to interrupt`. The first retry row was drawn 180-290 ms after Enter (four runs).
   - Three 429s, then a reply: the reply and the completion row follow; observed 4.16-4.39 s after Enter.
   - Persistent: the row runs to `attempt 10/10` (10 retries, 11 requests), then `∷ API Error: Request rejected (429) · mock-provider: rate limited` appears on row 8 and the composer shows `Resend your message to try again`. The final message names neither the limit type nor the reset time. Observed: 177.1-186.0 s after Enter. Two Ctrl+C exit with status 0.
   - The wait follows the backoff rule in both modes; the reset time does not set it. Static (`chunk-apeq4vjx.js`): the reset time sets the wait only in the retry watchdog's usage-limit path (`CLAUDE_CODE_RETRY_WATCHDOG_MAX_USAGE_LIMIT_WAIT_MS`), which these runs do not use. Other limit types (`chunk-xprtf9ga.js`) and the reset-time format (`chunk-k1v8mcjf.js`) are static readings.
3. **A TCP reset before the status line, print.** [connection-reset-before-response](../../../fixtures/print/connection-reset-before-response.json), evidence `b1e1b875-76ba-495b-a7fb-0212530b902d`.
   - Mock provider, starting from `main`'s copy: a new `reset` plan reads the request, sets `SO_LINGER` on with a zero timeout and closes the socket before the status line, so the client sees an RST instead of a FIN. It logs `dropped` like `close`; the log does not tell them apart. Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and 13/13 tests pass in the package; the new test reads `ConnectionReset` after the reset plan. A raw loopback client against the release binary used by the runs read end-of-stream after `close` and WSAECONNRESET (10054) after `reset` (`resetcheck.txt` in the evidence). The runs did not capture the mock's stderr, where a failed `SO_LINGER` call would be reported, so the RST of each run is inferred from that check, not observed per run.
   - Invocation: as in entry 1. Preconditions: `reset` or `close` twice, then a reply; or `reset` or `close` on every request.
   - Observed: a reset is handled exactly as an orderly close, with the same retries, waits, request shape, messages, records and exit status. Twice, then a reply: exit 0 and `Hello world.`; two `api_retry` records with `error_status` null and `error` `unknown`. Observed gaps: reset 522-594 ms then 1021-1218 ms, close 549-641 ms then 1039-1159 ms (four runs each).
   - Negative path, persistent: 11 attempts, then `API Error: Connection dropped (ECONNRESET). Check the gateway set in ANTHROPIC_BASE_URL, then try again.` on stdout and exit 1. Every body is byte-identical with `X-Stainless-Retry-Count` 0; the first request sends `Connection: keep-alive` and the retries omit it. Observed exit: reset 172.96-189.65 s, close 175.35-185.01 s after start.
4. **`retry-after` above 60 s on a 529, and below the backoff, print.** [retry-after-529-long-and-short](../../../fixtures/print/retry-after-529-long-and-short.json), evidence `566e7210-2249-4f0c-aaa4-47ced321e4db`.
   - Invocation: as in entry 1. Preconditions: 529 with `retry-after: 61` or `retry-after: 120`; four 500s with `retry-after: 1`, then a reply; two 500s and then two 529s, all with `retry-after: 1`, then a reply. Two 500s come first because three 529s in a row end the Turn ([retry-notice-terminal-stderr](../../../fixtures/print/retry-notice-terminal-stderr.json)), so a 529 alone never reaches a retry whose backoff is longer than 1.25 s.
   - Observed, 61 and 120: no wait and no retry. One request, then the plain 529 message (`API Error: 529 Overloaded. …`, which does not mention the header) and exit 1; observed exit 547-676 ms after start.
   - Observed, `retry-after: 1`: the wait is `max(1 s × (1 + 0-25 %), backoff)`, so the header sets retry 1 and the backoff sets retries 3 and 4, on 500 and on 529. Observed gaps, evidence `566e7210-…`, four runs per plan: four 500s, retry 1 1022-1217 ms, retry 2 1128-1249 ms, retry 3 2041-2432 ms, retry 4 4233-4478 ms; two 500s then two 529s, retry 1 1027-1183 ms, retry 2 1073-1223 ms, retry 3 2025-2422 ms, retry 4 4163-4888 ms. Both end with `Hello world.` and exit 0.
   - Static (`qF` in `chunk-0efmjznq.js`, `chunk-apeq4vjx.js`): `retry_after_too_long` fires when the header asks for more than `max(60000 ms, CLAUDE_CODE_OVERLOADED_RETRY_MAX_DELAY_MS × 1.25)`.
5. **Typing a draft during a retry wait, and Enter during the wait, 120x40.** [draft-during-retry-wait-120x40](../../../fixtures/terminal/draft-during-retry-wait-120x40.json), evidence `36de7fbc-56ff-44aa-9bb8-747f13438027`.
   - Invocation: `claude`, relaunched. Preconditions: four 500s, then `Hello world.`, then `Second answer.`. `Draft text` is typed 21-45 ms after the fourth 500, as soon as `attempt 4/10` shows, inside the fourth wait (4.0-5.0 s by the rule).
   - Observed, draft only: the draft goes to the composer (drawn cursor at row 37, column 12) and the countdown goes on; with a draft the footer leaves out ` · esc to interrupt`. The schedule does not change: the fifth request came 4062-4994 ms after the fourth 500 in the four runs. After the reply the draft stays in the composer, neither sent nor cleared, and no further request is sent. Ctrl+C clears the draft and shows the exit hint; the next Ctrl+C exits with status 0.
   - Observed, Enter 317-320 ms after the draft: the draft is queued, not sent. Row 8 shows `❯ Draft text` and row 9 `  ⎿  Queued · ctrl+x ctrl+s to send now`; the composer is empty with the placeholder `Press up to edit queued messages`, and the footer shows ` · esc to interrupt` again. No request is sent until the Turn ends. Then the queued prompt runs as its own Turn: a second session-title request and a main request 54-72 ms after the fifth, whose history is `Say hello.`, `Hello world.` and `Draft text`, with no interruption marker. `● Second answer.` and its completion row follow.
   - Static (`chunk-7efwbsvy.js`): the placeholder while queued messages exist.
6. **Esc during a 401 retry, 120x40.** [esc-during-401-retry-120x40](../../../fixtures/terminal/esc-during-401-retry-120x40.json), evidence `c9c42bc0-e589-4151-bfc3-d0577c07a017`.
   - Invocation: `claude`, relaunched. Preconditions: three 401s (`authentication_error`, `invalid x-api-key`), then a reply. Esc is pressed 441-444 ms after the third 401, inside the third wait (2.0-2.5 s by the rule).
   - Observed: before Esc the retry row shows `API error` for attempts 1-2 and `401 invalid x-api-key` from attempt 3, as in [error-401-120x40](../../../fixtures/terminal/error-401-120x40.json). Esc withdraws the Turn as during a 529 wait (wave-3 entry 5): the retry row and the prompt row disappear, `Say hello.` returns to the composer (drawn cursor at column 12), no interruption row is drawn, and no fourth request is sent before the next Enter.
   - Observed: Enter 3758-3759 ms after Esc resubmits. A second session-title request and a main request follow 40-45 ms after Enter, byte-identical in body and headers to the three before, with `Say hello.` once and no interruption marker. The reply and completion row follow; two Ctrl+C exit with status 0.
   - Observed gaps before Esc: 521-609 ms, then 1187-1207 ms (two runs).
   - Decision input: Esc cancels a pending retry and withdraws the Turn, for a 401 as for a 529 ([ADR 0009](../../../docs/adr/0009-retry-only-before-response-content.md), D7).
7. **Text-output interrupts before the first event and during a tool call, print.** [interrupt-text-output](../../../fixtures/print/interrupt-text-output.json), evidence `ac26de5e-7991-4f30-9096-732a56cd13b8`.
   - Invocation: `claude -p "Say hello."` (mock `--manual-ticks`, no tick) and `claude -p "Ping the loopback address."` (mock `--queue-events` with the wave-3 ping script, a probe allow rule for `ping -n 30 127.0.0.1`), text output, stdin at EOF. CTRL_C_EVENT is raised while the stream is held, or while `PING.EXE` runs.
   - Observed, both: stdout is `Execution error` with no line feed, stderr is empty and the exit status is 0. Before the first event the client closes the held connection with 0 events written, and a late tick writes nothing. During the tool call one request is made and the tool result is not sent. Observed from the event: before the first event, stdout 9.0-11.4 ms and exit 35.9-38.8 ms; during the tool call, stdout 37.8-48.7 ms and exit 57.9-71.7 ms, `PING.EXE` last seen 24.6-31.8 ms and first missing 64.5-67.9 ms.
   - Static (`chunk-jweyq8hm.js`): the text printer writes `Execution error` for `error_during_execution`, preceded on stderr by a stop notice only when one was recorded for that result; none was.
   - The stream-json forms are wave-3 entries 4 and 6.
8. **`--include-partial-messages` with thinking and tool-use blocks, print.** [stream-json-partial-thinking-and-tool](../../../fixtures/print/stream-json-partial-thinking-and-tool.json), evidence `f59eb9f0-2f3c-4020-97d1-b4ca3ae87296`.
   - Invocation: `claude -p "Think, then say hello." --output-format stream-json --verbose --include-partial-messages`, and `claude -p "Run the marker command." …` with the same flags; stdin at EOF. The mock answers with the wave-3 queued thinking and tool-use scripts; the tool's follow-up gets `Done.`.
   - Observed, thinking: `system/init`, `system/status` "requesting", then one `stream_event` per SSE event. A `system/thinking_tokens` record (estimated 8) follows the thinking block's `content_block_start`. `message_start`, that `content_block_start` and the `thinking_delta` carry `thinking_display` `updates`; the `signature_delta` and later events do not. The thinking `assistant` record (with `thinking_duration_ms` and `thinking_display`) comes after the signature delta and before the block's `content_block_stop`, then the text block streams the same way, then `message_delta`, `message_stop` and `result/success`; exit 0.
   - Observed, tool use: `content_block_start` (`tool_use`, input `{}`), one `input_json_delta`, the `assistant` record, `content_block_stop`, `message_delta`, `message_stop`; then the `user` record with the `tool_result` `c05w3-marker`, a second `system/status` "requesting", and the follow-up's partial events for `Done.`; two requests, exit 0.
   - Without the flag the same scripts give [stream-json-thinking-and-tool](../../../fixtures/print/stream-json-thinking-and-tool.json).

### Wave-5 corrections after review

An independent verifier checked `3fe5cb2` (evidence `f75c4b99-3428-47eb-bdd2-0a6712f1cf59`). It rejected no case and raised two hygiene points. Both are fixed here without new comparator runs: every value that stays compared holds in the original captures and in the verifier's.

- [interrupt-text-output](../../../fixtures/print/interrupt-text-output.json), during a tool call: `expected.process` gave the job's active-process count when the driver's wait returned (1) and the console host's lifetime (last seen 292-295 ms after the event) as if compared. Both come from the driver: its control-event helper stays attached to the run's console for 0.3 s after raising the event, which keeps the console host open. The verifier's helper detaches at once, and its runs read 0, with the console host last seen 23.4-36.6 ms and first missed 57.2-71.2 ms after the event. `process` now keeps what both drivers saw: `PING.EXE` under the comparator's `bash.exe`, not active when the exit was seen, and no process left in the job 1 s later. The figures moved to `processObserved`, marked not compared, and the conditions now state the helper's 0.3 s attachment.
- [x-should-retry](../../../fixtures/print/x-should-retry.json), the 400 fallback variants: `requestShape` gave the gaps (4-7 ms, 2-12 ms) as part of the expected shape. It now says "no retry wait". A normalization turns that into a timed rule with a tolerance: the gap before a fallback request is compared as shorter than 500 ms, the shortest backoff wait. The per-run gaps stay in `observedGapsMs` as observations. Under eight-way parallel load the verifier observed 5-6 ms and 4-28 ms (recomputed from its mock logs).
- Entry 1 above marks the same gaps as observations with their evidence ID.

### Still open after wave 5

A tool that ignores termination; Windows Terminal itself ([P50](64-close-the-release-scope-against-evidence.md)). Not covered by the wave-5 entries: `x-should-retry` on a 429 and in interactive mode; other limit types, overage headers and a reset more than 24 hours ahead; an HTTP-date `retry-after`, a value between 60 and 61 s, and `CLAUDE_CODE_OVERLOADED_RETRY_MAX_DELAY_MS`; a reset after the status line or mid-stream, and a reset interactively; Esc or Up with a queued prompt, `ctrl+x ctrl+s`, and a queued prompt when the Turn fails; Esc during the first or second 401 wait; `--include-partial-messages` with an interrupt.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-06, integration under owner delegation: `w2/tip` (`1a6c29d`) was merged into `main` with `--no-ff` as `284630449fd9c4086bc951845389045381d7f1d5`, without conflict. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests.
  - Integrated: the entries above, with their 6 fixtures under `fixtures/print/` and 2 under `fixtures/terminal/`, and the mock provider's ticks, error statuses and dropped connections.
  - These record the comparator's behavior; they are not a Ryuzi delivery. The independent verifier confirmed all 8 at `30cb5ae`; the later fix `d040fb8` (notes and one timing rule) was checked by its author only (wave 2 report, outcome table).
  - Still open: the unchecked Measurement item above.
- 2026-12-07, integration under owner delegation: `c05/w3-c05-interactive-errors-and-interrupts` (`300cdf9`) was merged into `main` with `--no-ff` as `7e7a4951ef405419cb2bc9853a3aa4380cb8e9fa`, and the C05 re-verification `c05/w3-c05-reverify-stream-and-interrupt` (`4700fc5`) as `c2c77408e606e8305430822966bba239f8f842c1`. On each commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests, and every fixture parses.
  - Conflicts: `tools/mock-provider` takes `c05/w3`'s version, which is `main`'s package plus `7ae0e2a` (queued event scripts answer targeted requests only) and its test; 9/9 tests pass. `tools/conpty-capture` keeps `main`'s version, so `32a2c98`'s reformat is dropped and the re-verification changes no tool. This ticket merged without conflict.
  - Integrated: the eight entries above as re-measured, with their 6 fixtures under `fixtures/print/` and 2 under `fixtures/terminal/` (`c2c77408…`), and wave-3 entries 1–8, with their 5 fixtures under `fixtures/print/` and 8 under `fixtures/terminal/` (`7e7a4951…`). The [register](../../../plans/compatibility-register.md) rows and its F05 evidence map now cite the re-measured IDs, and the M0 exit cell of the [delivery map](../../../plans/README.md) lists the new fixtures.
  - These record the comparator's behavior; they are not a Ryuzi delivery. Wave 3 entries: the round-3 verifier confirmed the five fixtures changed in its round at `300cdf9` (`0541217c-…`) and rejected none. Re-measurement: the round-3 verifier confirmed all 8 at `4700fc5` but kept no raw capture and found its Credential Manager snapshot unusable; the last retained verifier capture is round 2's `f69c793f-…` at `32a2c98` (wave 3 report, finding 6).
  - Corrected with the integration: the probe conditions said the superseded wave-1 captures still held the account name and had no `REDACTIONS.md`. The D9 pass of 2026-12-06 had already redacted them; each has a dated `REDACTIONS.md`, and the line now says so. D7 and D9 references cite [ADR 0009](../../../docs/adr/0009-retry-only-before-response-content.md) and [ADR 0011](../../../docs/adr/0011-tools-clearances-records-and-raw-captures.md).
  - Accepted with the integration and left for wave 4 (wave 3 report, findings 4 and 7): the two re-measured terminal fixtures do not state the dummy key form on which the helper request's model depends, and `error-400-120x40.json` does not state when the prompt is submitted, on which its "2 s more" step depends.
  - Still open: the unchecked Measurement item above and the items under "Still open after wave 3".
- 2026-12-07, integration under owner delegation: `w4/tip` (`033ad69`), which carries `c05/w4-rate-limit-connect-retry-after` (`f11110d`) and the [wave 4 report](../waves/w4.md), was merged into `main` with `--no-ff` as `3dbc9eaa57ea36e1749c273746d1bb39b54a0ba9`, without conflict. On that commit the root crate passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, with the ignored pseudo-console and live print lanes; `tools/conpty-capture` passes fmt, Clippy with `-D warnings` and 2/2 tests; `tools/mock-provider` passes fmt, Clippy with `-D warnings` and 12/12 tests; and every fixture and clearance parses.
  - Integrated: wave-4 entries 1–8, with their 7 new fixtures (3 under `fixtures/print/` and 4 under `fixtures/terminal/`), the key form stated in the ten terminal fixtures of entry 1, the 400 fixture's submit timing, and `tools/mock-provider`'s response headers and close before the status line. This settles the two items the previous integration left for wave 4. The [register](../../../plans/compatibility-register.md) and the M0 exit cell of the [delivery map](../../../plans/README.md) list them. With it, F05 covers the 429, connection-error and `retry-after` inputs that [ADR 0009](../../../docs/adr/0009-retry-only-before-response-content.md) asks for before P08 and P10.
  - These record the comparator's behavior; they are not a Ryuzi delivery. Round 1 (`43680b05-…`) at `ccaeb93` rejected the two interactive fixtures, which were re-measured (`ac5ac1f4-…`, `3ef0a7fe-…`); round 2 (`a390b128-…`) at `f11110d` confirmed the five changed fixtures and rejected none (wave 4 report, outcome table).
  - Accepted with the integration (wave 4 report, finding 4): the F05 register rows for the 429, connection-error, `retry-after` and helper key-form entries were written by the consolidation from this ticket and the fixtures, and no verifier read them; the completeness check compared a sample with the fixtures and found them in agreement.
  - Still open: the unchecked Measurement item above and the items under "Still open after wave 4".
- 2026-12-07, integration under owner delegation: `w5/tip` (`4eae552`), which carries `c05/w5-c05-retry-inputs-and-tcp-reset` (`dd22139`) and the [wave 5 report](../waves/w5.md), was merged into `main` with `--no-ff` as `1dcc292f037a8e782a179bba8cf8385d2d809551`, without conflict. On that commit the root crate passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, with the ignored pseudo-console and live print lanes; `tools/conpty-capture` passes fmt, Clippy with `-D warnings` and 2/2 tests; `tools/mock-provider` passes fmt, Clippy with `-D warnings` and 13/13 tests; and all 157 fixtures and 51 clearances parse.
  - Integrated: wave-5 entries 1–8, with their 9 new fixtures (6 under `fixtures/print/` and 3 under `fixtures/terminal/`), and `tools/mock-provider`'s `reset` plan and its test. With it, F05 covers the remaining retry inputs that P08 and P10 need: `x-should-retry`, the unified rate-limit headers, a TCP reset before the status line and `retry-after` above 60 s and below the backoff. The [register](../../../plans/compatibility-register.md) and the M0 exit cell of the [delivery map](../../../plans/README.md) list them.
  - These record the comparator's behavior; they are not a Ryuzi delivery. Round 1 (`f75c4b99-…`) at `3fe5cb2` rejected no case and raised the two hygiene points fixed above; round 2 (`424d2dd4-…`) at `dd22139` re-ran the two changed fixtures and confirmed them. The other seven rest on round 1 alone (wave 5 report, outcome table and finding 7).
  - Accepted with the integration (wave 5 report, finding 7): that each reset was an RST is inferred from a raw-client check of the same mock binary, not captured per run.
  - Still open: the unchecked Measurement item above and the items under "Still open after wave 5".
