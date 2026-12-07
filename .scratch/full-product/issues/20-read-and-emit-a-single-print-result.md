# P05: Read and emit a single print result

ID: P05

Status: ready-for-agent

Milestone: M1

Families: F01

Seams: S1, S3

Requires gates: D0

Predecessors: P01

Clearance: recorded

Integrated: 3dbc9eaa57ea36e1749c273746d1bb39b54a0ba9 for `-p` with the prompt on stdin, `-p "<prompt>" --output-format json`, `-p` with no input, `-p` with whitespace-only input, `-p --output-format nope` and `-p --input-format nope`, each with the model configured from `ANTHROPIC_MODEL` as its clearance scopes it, and the live S6 smoke against the local Ollama server, with the 20 refused argument lists pinned (a boundary, not parity). 1dcc292f037a8e782a179bba8cf8385d2d809551 for wave 5's entries: [ADR 0020](../../../docs/adr/0020-require-a-configured-model-in-print-mode.md)'s no-model line (a deliberate difference, not parity) and JSON values, the print argument forms, the argument-plus-stdin join and JSON with the prompt on stdin, the input and value errors and [ADR 0019](../../../docs/adr/0019-leave-at-most-an-empty-ryuzi-temporary-directory.md)'s temporary root, each answered entry with the Model configured from `ANTHROPIC_MODEL`, with the 17 refused argument lists and 5 Provider settings of the boundary record pinned (a boundary, not parity). `--model` and the `model` setting in print mode, the stream-json formats and every other entry: pending.

Blocked by: none for the recorded entries: [`-p` with the prompt on stdin](../clearances/P05.json), [`-p "<prompt>" --output-format json`](../clearances/P05-json-result.json) with [ADR 0020](../../../docs/adr/0020-require-a-configured-model-in-print-mode.md)'s values, [`-p` with no input](../clearances/P05-no-input.json), [`-p` with whitespace-only input](../clearances/P05-whitespace-only-input.json), [`-p --output-format nope` and `-p --input-format nope`](../clearances/P05-invalid-formats.json), the [live smoke against the local Ollama server](../clearances/P05-live-ollama-smoke.json) (S6), and, in wave 5: [ADR 0020's no-model line](../clearances/P05-no-model-line.json), the [print argument forms](../clearances/P05-print-argument-forms.json) (`-p "<prompt>"` with text output, the explicit text formats, `--print`, `-p -p`, a prompt before `-p`, a reordered or repeated `--output-format json`, and `--output-format nope -p`), the [argument-plus-stdin join and JSON with the prompt on stdin](../clearances/P05-argument-and-stdin-join.json), the [input and value errors](../clearances/P05-input-and-value-errors.json) (`-p ""`, a whitespace argument with JSON, the missing values and the two stream-json requirement errors), and [ADR 0019's temporary root](../clearances/P05-temporary-root.json). In wave 6, for cycle 3: [`-p --model` with a full or provider-qualified ID](../clearances/P05-model-option.json); the [`model` setting in a trusted workspace, under `ANTHROPIC_MODEL` and `--model`](../clearances/P05-model-setting.json); an [untrusted workspace's same-Provider model](../clearances/P05-untrusted-project-model.json) under [ADR 0006](../../../docs/adr/0006-ignore-untrusted-routing-settings-in-print-mode.md); [ADR 0020's no-model line under the remaining Provider settings, and the check order](../clearances/P05-no-model-conditions.json); and [P05's other diagnostics with stderr closed](../clearances/P05-print-errors-stderr-closed.json). Each answered entry runs with a configured Model. Every other print invocation ([P01: Query the native CLI](16-query-the-native-cli.md) for the CLI entries) requires its own scoped cycle and accepted M0 contract. Among them are the stream-json formats themselves ([P08](22-stream-an-anthropic-reply.md), [ADR 0028](../../../docs/adr/0028-close-m1-with-p01-cycle-6-and-p05-cycle-3.md)), a Model on a Provider other than Anthropic, a missing credential and a non-`http` base URL. Until then, it stays non-successful with `ryuzi: unsupported invocation`, no request and no entry, as the [print boundaries](../clearances/P05-uncleared-boundaries.json) pin. Aliases and IDs outside the comparator's catalog are the exception: Ryuzi has no alias or catalog, so it sends them unchanged ([ADR 0001](../../../docs/adr/0001-parity-contract.md), [ADR 0003](../../../docs/adr/0003-substitute-identity-in-root-help.md)), which is pinned, not parity.

M1 scope ([ADR 0028](../../../docs/adr/0028-close-m1-with-p01-cycle-6-and-p05-cycle-3.md)): the delivered entries plus cycle 3. Cycle 3 is `--model` and the `model` setting in print mode under [ADR 0020](../../../docs/adr/0020-require-a-configured-model-in-print-mode.md), with [ADR 0006](../../../docs/adr/0006-ignore-untrusted-routing-settings-in-print-mode.md) for an untrusted workspace's setting. It also covers closed stderr for P05's other diagnostics: the input and value errors beyond `-p` with no input, the two stream-json requirement errors and ADR 0020's no-model line. The stream-json formats leave P05 and M1 for [P08](22-stream-an-anthropic-reply.md) in M2, and [P05-uncleared-boundaries.json](../clearances/P05-uncleared-boundaries.json) now names P08 as their owner. Until P08 delivers them, they stay refused as that record pins. M1 is Complete once cycle 3 is integrated on `main` with P03, P04 and P01's cycle 6.

## Delivery

- [ ] Cycle 3 (M1, ADR 0028): `--model` and the `model` setting in print mode, an untrusted workspace's model under ADR 0006, ADR 0020's no-model line under the remaining Provider settings, and closed stderr for P05's other diagnostics, each compared at its seams.
- [x] Exercise the production entry/codec with a controlled result and EOF; text and single-result JSON use the measured channels, malformed input adds no decoration or TUI. No test-only CLI. The result comes from the Anthropic Messages adapter, configured from `ANTHROPIC_API_KEY` and `ANTHROPIC_BASE_URL` and run against `tools/mock-provider` at S3 ([ADR 0008](../../../docs/adr/0008-print-source-uses-the-anthropic-adapter.md)).
- [x] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P01](16-query-the-native-cli.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-07, workflow under owner delegation: verified delivery of the recorded entries (`-p` with the prompt on stdin, `-p "<prompt>" --output-format json`, `-p` with no input, `-p` with whitespace-only input, `-p --output-format nope` and `-p --input-format nope`, and the live S6 smoke) on `p05/w4-print-codec-anthropic-adapter` at `168403b4e03a3469479ab55293224d21ead41689`. Each Delivery box above is checked because its entries passed.
  - Commits: `81fe541b584470b2213cfd07aac1ac11838de0b5` (clearance), `477c7919d5299d57fe91809a5016ee0acdcd707e` (failing tests), `168403b4e03a3469479ab55293224d21ead41689` (implementation). The branch starts at `536a155` (P01 wave 4, not integrated), and main at `03a8f84` is its ancestor.
  - Design: `-p` reads piped stdin to EOF and joins it to the prompt argument with LF, leaving out an empty part. An empty prompt, or one that is only ECMAScript whitespace, fails before the Provider is configured. The Anthropic Messages adapter (`src/adapters/output/anthropic.rs`, over the plain-HTTP client in `http.rs`) takes `ANTHROPIC_BASE_URL`, `ANTHROPIC_API_KEY` and `ANTHROPIC_MODEL`. It sends one streamed `POST /v1/messages` with the prompt as the only user text block, `max_tokens` 32000 and thinking disabled. Its headers are Accept, Content-Type, its own `User-Agent: ryuzi/0.1.0`, anthropic-version, x-api-key, Host and Content-Length; it sends none of the comparator's identity headers (ADR 0017). The JSON result is assembled in the measured key order with `serde_json` 1.0.154 for escaping, the version P02 uses. `--output-format` and `--input-format` values are checked while parsing. The stream-json formats, any other argument and a missing model stay non-successful, with no request.
  - Test first: at `477c791` the five mock-backed tests failed for the expected reason (exit 1 and `ryuzi: unsupported invocation`), and `print_boundaries_stay_non_successful_without_a_request` passed. All pass at `168403b`.
  - Checks at `168403b`: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass, in the dev and release profiles (16 unit tests, 16 + 1 + 6 integration tests, 4 ignored). The ignored live lane, `cargo test --locked --test print -- --ignored`, passes against the local Ollama server. No tool under `tools/` changed.
  - Parity, evidence `87a8e501-93d0-4e6e-8c60-ee9ded723237`:
    - The comparator (sha256 `22c67de3…a9a`, unchanged before the first probe and after the last) re-ran every 186fa34 print case and whitespace-only input, two fresh runs each, with and without `ANTHROPIC_MODEL=claude-opus-5-5`. Ryuzi release ran the same cases twice each, and Ryuzi debug ran the model cases once each.
    - Probe conditions: scrubbed environment, the refusing loopback proxy at 127.0.0.1:19180 (never contacted), the dummy key `sk-ant-mock-not-a-real-key`, the full ancestor check (clean), and Credential Manager target names unchanged (41 before and 41 after).
    - With the model configured, all seven cases match on stdout, stderr, exit status, request count, method and path, model, stream and the last user text block, and on the temporary directory (`claude/` mapped to `ryuzi/`, fswatch probe left out per ADR 0015). Workspace, home and app data stay empty. The JSON result has the same keys in the same order at every level, with equal values except normalized timings and UUIDs and the catalog values below.
    - Without a model, no-input, whitespace and invalid formats also match.
    - Header names as sent are recorded per case: the comparator adds X-Claude-Code-Session-Id, eight X-Stainless-*, anthropic-beta, anthropic-dangerous-direct-browser-access, x-app, Connection and Accept-Encoding, and targets `/v1/messages?beta=true`.
  - Live (S6): `ryuzi -p` against `http://127.0.0.1:11434` with `qwen3:0.6b` and thinking disabled exited 0 with a non-empty reply and LF in every run; a 2+3 prompt answered "2 + 3 = 5". The `ryuzi-ollama` container was used as found.
  - Unverified:
    - `-p` with no model configured: the comparator answers with its built-in default, while Ryuzi fails with `ryuzi: unsupported invocation` and sends nothing. This waits for a Provider catalog or default decision (ADR 0001).
    - `total_cost_usd` and modelUsage `costUSD`, `contextWindow`, `maxOutputTokens`, `provider` and `costBasis`, which come from the comparator's catalog and price list. For a model outside that catalog, the comparator also writes `[claude-code:unrecognized_model]` to stderr.
    - The comparator's profile and session file; Ryuzi writes none in this cycle.
    - https/TLS base URLs, proxies, timeouts, retries, HTTP and stream error replies (unit-tested only), stdin that stays open, the 10 MB stdin limit, the prompt argument together with stdin, other Unicode whitespace, the choice check without `-p`, `--option=value`, the stream-json formats, non-UTF-8 argv and platforms other than Windows.
  - Notes for the owner:
    - The entry text names proxy port 19990, but this run used its assigned port 19180.
    - P02 leaves the temporary directory unchanged, while P05 creates `ryuzi/` there to match the comparator's `claude/`.
    - Integrating with P02 will conflict in `src/main.rs`, `src/adapters.rs`, `src/adapters/input/cli.rs`, `src/domain.rs`, `src/adapters/output.rs`, `Cargo.toml` and `Cargo.lock`.
    - Earlier evidence `49ef0bae` was captured under the real home; it is reported here and was not modified.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, workflow under owner delegation: addressed the Spec review of `7ef3223` (one blocking finding, four minor). Verified on `p05/w4-print-codec-anthropic-adapter` at `277b7f6`.
  - Commits:
    - `6adf6f5` adds the failing boundary test.
    - `277b7f6` is the fix.
    - The commit that adds this comment records the change.
  - Blocking: the print grammar accepted print invocations that no clearance covers. Fixed by narrowing, not by widening the clearance.
    - `cli::parse` now answers only `-p` alone, `-p` and one prompt argument, and `-p`, a prompt argument and `--output-format json`, in that order. It also rejects `-p` followed by a format option whose value is not one of its choices.
    - After reading stdin, `print::run` answers a prompt argument only when stdin is empty: as text only when the argument is a non-empty whitespace prompt (the whitespace fixture), and as JSON only when it has text.
    - Everything else with `-p` or `--print` now exits 1 with `ryuzi: unsupported invocation`, sends nothing and leaves no entry. That covers `--print`, other orders, repeated options, explicit text formats, a prompt argument with text output, JSON with the prompt on stdin, a prompt argument with non-empty stdin, `-p ""`, a whitespace argument with JSON, and `-p --output-format` or `-p --input-format` without a value.
    - [P05-uncleared-boundaries.json](../clearances/P05-uncleared-boundaries.json) records these 20 argument lists, and the five entry clearances name their edges.
  - Minor findings:
    - No-model boundary: with no model configured, a prompt with text is refused before `temp/ryuzi/` is created, so it leaves no entry. The boundary test now checks every observed directory and the exact stderr. `TurnError::NotConfigured` is gone: `main` passes the configured Provider as an `Option`.
    - modelUsage: the reason given for `provider` and `contextWindow` is corrected in [P05-json-result.json](../clearances/P05-json-result.json). The comparator reports `"firstParty"` and 1000000 for both claude-opus-5-5 and qwen3:0.6b, a model outside its catalog, so neither value is a catalog entry. Ryuzi's `"anthropic"` and 0 have no measurement behind them. Both stay unverified, flagged for an owner ruling on Ryuzi's provider name and context window.
    - Temporary directory: `RYUZI_TMPDIR` (ADR 0004) is not read, and Rust prefers TMP to TEMP on Windows, while a Node-style lookup prefers TEMP. Both are now listed as unverified, since every compared run set TEMP and TMP to the same directory.
    - Error replies: the unverified note in [P05.json](../clearances/P05.json) now names `fixtures/print/invalid-key-401.json`, `connection-dropped-mid-stream.json` and `retry-before-stream.json` for P08 and P10. Their argv, `-p "Say hello."`, is itself a boundary now.
  - Test first: `print_boundaries_stay_non_successful_without_a_request` failed at `6adf6f5`, on the first case: `temp/ryuzi/` was left behind with no model. A direct run of the pre-fix debug binary showed that 18 of the 20 lists reached the input checks, the Provider or a parser message. Only the two stream-json lists were refused. All 20 are refused at `277b7f6`.
  - Checks at `277b7f6`:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes in the dev and release profiles: 16 unit tests, then cli_root 16, cli_version 1 and print 6, with print 1 and terminal_help 3 ignored.
    - The ignored live lane, `cargo test --locked --test print -- --ignored`, passes against the local Ollama server.
    - No tool under `tools/` changed.
  - Parity, evidence `e52ab76c-eaeb-4f1a-9e55-0ea5e02fb319`. Its harness is adapted from `87a8e501`, which is unchanged.
    - Before the first probe and after the last, the comparator's sha256 was `22c67de3…a9a`.
    - Probe conditions: a scrubbed environment; the refusing proxy at 127.0.0.1:19180, never contacted; the dummy key; a clean ancestor check; and Credential Manager target names unchanged, 41 and 41 in every batch.
    - The comparator re-ran the 15 cleared cases twice. Ryuzi release built from `277b7f6` ran them twice, and Ryuzi debug ran the model cases once. Every cleared case matched as in `87a8e501`.
    - Each of the 18 new boundary lists ran once on the comparator and once on each Ryuzi profile, with the model configured. Ryuzi refused every one, and the two no-model cases, with no request and no entry.
    - The comparator answered or reported an error for each boundary. Its results are recorded in `MANIFEST.md` as documentation for a later cycle.
    - One boundary measures the join order for the first time: the comparator sends a prompt argument and stdin as the argument, LF and stdin.
    - Live (S6) with `qwen3:0.6b`: text, arithmetic ("2 + 3 = 5") and JSON each exited 0 with a non-empty reply and LF.
  - Unverified:
    - `-p` with no model configured. The comparator answers with its built-in default; Ryuzi refuses and leaves nothing. This waits for a Provider catalog or default decision (ADR 0001).
    - `total_cost_usd` and modelUsage `costUSD`, `maxOutputTokens` and `costBasis`, which follow the comparator's catalog and price list.
    - modelUsage `provider` and `contextWindow`, which are flagged for an owner ruling.
    - The `[claude-code:unrecognized_model]` stderr line.
    - The comparator's profile and session file.
    - Request body fields beyond those compared.
    - https/TLS base URLs, proxies and timeouts.
    - HTTP and stream errors and retries: the three fixtures above, with Ryuzi's own single-attempt stderr wording.
    - Stdin that stays open or is a terminal, and the 10 MB stdin limit.
    - Unicode whitespace other than spaces, tabs and CRLF.
    - The temporary directory's TMP/TEMP order and `RYUZI_TMPDIR`.
    - The choice check without `-p`, `--option=value`, other invalid values and several invalid options.
    - Every boundary list above, the stream-json formats, non-UTF-8 argv and platforms other than Windows.
  - Notes for the owner:
    - The comparator handles most boundary lists. Clearing `-p "<prompt>"` with text output, `--print` and free option order needs its own cycle with fixtures. The error fixtures above already assume `-p "<prompt>"`.
    - The earlier notes stand: proxy port 19180 was used instead of 19990, `ryuzi/` against P02's untouched temporary directory, the P02 merge conflicts, and the `49ef0bae` capture under the real home.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, workflow under owner delegation: verified delivery of the recorded entries after the fix, on `p05/w4-print-codec-anthropic-adapter` at `9428aef5cad9d0d7434d3ae6a140fae15e5337ca`, whose code is `277b7f665fb44f1a34a09a829428258487ad2c47`. The Parity, Standards and Spec checks of this workflow passed: Parity matched every entry under the condition below, and Standards and Spec approved with minor findings only. Both Delivery boxes stay checked, because their entries were compared and matched.
  - Commits:
    - `81fe541b584470b2213cfd07aac1ac11838de0b5` records the clearance.
    - `477c7919d5299d57fe91809a5016ee0acdcd707e` adds the failing entry tests.
    - `168403b4e03a3469479ab55293224d21ead41689` is the first implementation, and `7ef32239f5a5d59a46b2c4b2706855622dee4d30` recorded its first verification.
    - `6adf6f518916c2b6cca7413a340b486eab653e5c` adds the failing boundary test.
    - `277b7f665fb44f1a34a09a829428258487ad2c47` narrows the grammar. It is the verified code and carries the git note.
    - `9428aef5cad9d0d7434d3ae6a140fae15e5337ca` narrows the records.
    - The commit that adds this comment records the delivery.
    - The branch starts at `536a155` (P01 wave 4, not integrated), and main at `03a8f84` is its ancestor.
  - Test first, reproduced by the Standards review in temporary worktrees: at `477c791` the five entry tests fail on stderr (`ryuzi: unsupported invocation`) and the boundary test passes; at `6adf6f5`, on the `168403b` code, `print_boundaries_stay_non_successful_without_a_request` fails because the temporary directory was modified, and the other five pass. All pass at `277b7f6`.
  - Checks at `9428aef`, re-run independently by the Parity, Standards and Spec checks:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes in the dev and release profiles: 16 unit tests, then cli_root 16, cli_version 1 and print 6, with print 1 and terminal_help 3 ignored.
    - The ignored live lane, `cargo test --locked --test print -- --ignored`, passes against the local Ollama server (run by Parity).
    - No tool under `tools/` changed.
  - Parity, evidence `82576cf7-0da2-4423-ab29-e6cf5d66786c`, with a harness written for this verification:
    - Ryuzi release and debug were built from a clean checkout of `9428aef` with `--locked`, outside the repository. The comparator's sha256 was `22c67de3…a9a` before, between and after the batches.
    - Probe conditions: an environment built from scratch, the same on both sides; fresh per-run directories, with HOME and USERPROFILE at the run root and the profile, temporary directory and app data inside it; `CLAUDE_CONFIG_DIR` and `RYUZI_CONFIG_DIR` set; the refusing proxy at 127.0.0.1:19180, never contacted; the dummy key; a fresh `tools/mock-provider` per run; a kill-on-close job per process; a clean ancestor check before each batch and run; and Credential Manager target names unchanged, 41 and 41 in all 5 batches.
    - The comparator ran the 14 cleared cases twice: the five 186fa34 print cases, plus whitespace on stdin and as a prompt argument, each with and without `ANTHROPIC_MODEL=claude-opus-5-5`. All 28 runs agree with their fixtures, including the 21 header names in the fixtures' order and spelling, the body key order and values, and the normalized profile and temporary entries.
    - Ryuzi release ran the same cases twice and Ryuzi debug once. The 12 cases other than the two replies without a model match in all 36 pairs. That covers stdout and stderr bytes, exit status, request count, method, path, model, stream, the last user text block byte for byte, the temporary directory (`claude/` mapped to `ryuzi/`, fswatch probe left out per ADR 0015), empty workspace, home and app data, and process counts.
    - The JSON result has the same 26 keys, and every nested key, in the same order at every level. Values are equal apart from the normalized timings and UUIDs and the catalog values listed under Unverified. Ryuzi's `session_id` differs from its `uuid`.
    - Ryuzi's headers as sent are Accept, Content-Type, `User-Agent: ryuzi/0.1.0`, anthropic-version, x-api-key, Host and Content-Length. It sends none of the comparator's identity headers (ADR 0017).
    - Ryuzi release refused all 20 lists of [P05-uncleared-boundaries.json](../clearances/P05-uncleared-boundaries.json) with exit 1, `ryuzi: unsupported invocation` and LF, empty stdout, no request and no entry. These are pinned refusals, not parity.
    - Live (S6): Ryuzi release against `http://127.0.0.1:11434` with `qwen3:0.6b` exited 0 with a non-empty reply, LF and empty stderr for a text prompt and an arithmetic prompt ("2 + 3 = 5"). The Ollama log shows both requests answered 200. The `ryuzi-ollama` container was only read.
    - Redaction: the account name appeared in a scratch binary path in 68 harness-written files and was replaced with `<user>`, as the capture's REDACTIONS.md records. A re-scan found nothing further.
    - Deviation: the entry names proxy port 19990; the assigned port 19180 reproduces the same condition.
  - Condition of the verdict: stdin-text and json-result match only with `ANTHROPIC_MODEL` set on both sides. Under the fixtures' literal environment, with only `ANTHROPIC_API_KEY` and `ANTHROPIC_BASE_URL` (ADR 0008), the comparator answers with its built-in default model and exit 0, while Ryuzi exits 1 with `ryuzi: unsupported invocation`, sends nothing and leaves no entry. Parity counted this as product identity, because the fixtures list the default model under `identity.undecided.model`. If the owner rules that condition in scope, these two entries are a mismatch. The input and format errors match with and without a model.
  - Reviews: Standards approved with five minor findings and Spec with four; none blocks. Spec confirmed that the fix resolves its earlier blocking finding and found nothing implemented outside the cleared scope. Each finding is listed below, under Unverified or Notes for the owner.
  - Unverified:
    - `-p` with no model configured (the condition above). This waits for a Provider catalog or default decision (ADR 0001).
    - `total_cost_usd` and modelUsage `costUSD`, `maxOutputTokens` and `costBasis`, which follow the comparator's catalog and price list: 0.00014800000000000002, 128000 and `list` on the comparator; 0, 32000 and `unknown` on Ryuzi.
    - modelUsage `provider` and `contextWindow`: `firstParty` and 1000000 on the comparator, `anthropic` and 0 on Ryuzi. Both are flagged for an owner ruling.
    - `fast_mode_state` and `fast_mode_disabled_reason` (Spec): Ryuzi's values equal the comparator's, but the fixture lists `fast_mode_state` under `identity.undecided.result`. They are not a parity claim, although [P05-json-result.json](../clearances/P05-json-result.json) and `tests/print.rs` still treat them as measured.
    - The `[claude-code:unrecognized_model]` stderr line, the comparator's profile and session file, and request body fields beyond those compared.
    - https/TLS base URLs and proxies. Timeouts (Standards): `http::post` sets none, so a Provider that accepts the connection and never answers leaves `ryuzi -p` waiting (P08, P10).
    - HTTP and stream errors and retries: `fixtures/print/invalid-key-401.json`, `connection-dropped-mid-stream.json` and `retry-before-stream.json` (P08, P10).
    - Stdin that stays open or is a terminal, and the 10 MB stdin limit. With a stdin pipe that stays open, argv-only refusals such as `-p "<text>"` with text output and `-p ""` wait for EOF before refusing (Standards). A stdin read error is reported as missing input (Standards). Non-UTF-8 or BOM-prefixed stdin (Spec).
    - Closed output streams. With the stderr reader closed, a print error path exits 101 and writes nothing, as the Standards review measured on the debug build; the same `eprintln!` pattern is on the P01 base, and no fixture on this base covers a closed stderr. A stdout reader that closes during print output (Spec).
    - An empty reply text: Ryuzi prints a lone LF, and the JSON `result` is empty (Spec).
    - Unicode whitespace other than spaces, tabs and CRLF.
    - The temporary directory's TMP/TEMP order and `RYUZI_TMPDIR`.
    - The choice check without `-p`, `--option=value`, other invalid values and several invalid options.
    - Refusals that the clearances call pinned but no record or test covers (Spec): a missing or empty `ANTHROPIC_API_KEY`, a missing or non-http `ANTHROPIC_BASE_URL`, and a format value starting with `-`. The code refuses them before any request or entry, but this is checked by review only.
    - Every list in the boundary record, the stream-json formats, non-UTF-8 argv and platforms other than Windows.
  - Notes for the owner:
    - The `ANTHROPIC_MODEL` contract (Spec): every successful entry reads it, and its only characterization is the interactive `fixtures/selection/env-model-120x40.json` (F04). ADR 0008 keeps Model selection in M2, so P05 reads it as a minimal precursor to M2 selection. The clearances do not yet cite that fixture.
    - Layout (Standards): `print::run` in the input adapter orders the input check, the temporary-directory effect, the Provider call and the output, with the Provider passed in from `main`. plans/001-product-design.md assigns Turn submission and effect ordering to `src/application/`, so this should move there when the interactive Turn lands. `domain::turn::Reply` carries `max_output_tokens`, which is a request parameter.
    - The comparator answers most boundary lists. Clearing them needs its own cycle with fixtures.
    - The branch builds on the unintegrated P01 wave 4 branch (`536a155`), which must be integrated first. Integrating with P02 will conflict in `src/main.rs`, `src/adapters.rs`, `src/adapters/input/cli.rs`, `src/domain.rs`, `src/adapters/output.rs`, `Cargo.toml` and `Cargo.lock`. P02 leaves the temporary directory untouched, while P05 creates `ryuzi/`.
    - Evidence `87a8e501` and `e52ab76c` were not modified. Earlier evidence `49ef0bae` was captured under the real home; it is reported only (D9).
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, integration under owner delegation: `w4/tip` (`033ad69`), which carries `p05/w4-print-codec-anthropic-adapter` (`30632d9`, on top of P01 wave 4) and the [wave 4 report](../waves/w4.md), was merged into `main` with `--no-ff` as `3dbc9eaa57ea36e1749c273746d1bb39b54a0ba9`, without conflict. On that commit `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass in the root crate (16 unit, 16 `cli_root`, 1 `cli_version`, 6 `print`), and so do the live print lane, `cargo test --locked --test print -- --ignored`, against the local Ollama server with `qwen3:0.6b` (1/1, the container used as found) and the pseudo-console lane (3/3). fmt, Clippy with `-D warnings` and the tests pass in `tools/conpty-capture` (2/2) and `tools/mock-provider` (12/12).
  - Integrated, delivered and verified at S1 and S3 against `tools/mock-provider`: the six print entries above, each with the model configured from `ANTHROPIC_MODEL` as the clearances scope them, and the live S6 smoke (`82576cf7-…`; implementer's `87a8e501-…` and `e52ab76c-…`). The 20 refused argument lists of [P05-uncleared-boundaries.json](../clearances/P05-uncleared-boundaries.json) are integrated as pinned refusals, not as parity.
  - Conditional on D18 (wave 4 report, finding 3): under the fixtures' literal environment, with only `ANTHROPIC_API_KEY` and `ANTHROPIC_BASE_URL`, the comparator answers with its built-in default model while Ryuzi refuses. If D18 brings that condition into scope, stdin text and the JSON result reopen. Reading `ANTHROPIC_MODEL` before M2's selection, the JSON result's catalog-derived values (`total_cost_usd`, `modelUsage` `costUSD`, `provider`, `contextWindow`, `maxOutputTokens` and `costBasis`) and the `fast_mode_*` values, which the fixture lists as undecided but P05 emits and tests as measured, are also D18's and are not a parity claim.
  - Accepted with the integration and left for a later P05 cycle (wave 4 report, findings 3 and 6): the refusals for a missing key, a non-`http` base URL and a format value starting with `-`, which the clearances call pinned but no test covers; no HTTP timeouts; a stdin read error reported as empty input; argv-only refusals that wait for stdin's EOF; and the print error paths exiting 101 when stderr's reader has gone.
  - Still unverified: the items in the preceding Unverified list.
- 2026-12-07, decision under owner delegation: D18 is settled by [ADR 0020](../../../docs/adr/0020-require-a-configured-model-in-print-mode.md), a deliberate difference.
  - Ryuzi has no built-in default Model. Under the fixtures' literal environment, the comparator answers and Ryuzi refuses: that is the recorded difference, not a mismatch, so stdin text and the JSON result do not reopen. Parity checks of these entries set a Model on both sides.
  - Reading `ANTHROPIC_MODEL` before M2 is accepted. The JSON result keeps every key and type. `total_cost_usd` and `costUSD` are 0, `contextWindow` and `maxOutputTokens` come from the Provider's model listing or are 0, `provider` is the registry ID, `costBasis` is `"unknown"`, and `fast_mode_*` keep the comparator's fast-mode-off values.
  - For the next P05 cycle: the no-model line `Error: No model is configured. Pass --model, set "model" in settings, or set ANTHROPIC_MODEL.` with its test, and `maxOutputTokens` 0 instead of 32000, which is the `max_tokens` Ryuzi sends and not a listing value. `--model` and the `model` setting in print mode need their own scoped cycles.
  - The temporary directory follows [ADR 0019](../../../docs/adr/0019-leave-at-most-an-empty-ryuzi-temporary-directory.md), and a connection failure follows [ADR 0021](../../../docs/adr/0021-no-start-up-reachability-check.md): its message names the Provider and its base URL.
- 2026-12-07, workflow under owner delegation: delivered P05 cycle 2 (wave 5) on `p05/w5-p05-no-model-line-and-print-forms` at `84864e24c84a126695b54b0931d540360697b0bf`. The cycle covers [ADR 0020's no-model line](../clearances/P05-no-model-line.json) and [JSON values](../clearances/P05-json-result.json), the [print argument forms](../clearances/P05-print-argument-forms.json), the [argument-plus-stdin join](../clearances/P05-argument-and-stdin-join.json), the [input and value errors](../clearances/P05-input-and-value-errors.json), [ADR 0019's temporary root](../clearances/P05-temporary-root.json), and tests for the [pinned refusals](../clearances/P05-uncleared-boundaries.json).
  - Commits:
    - `c0ae2aba317501faed31acd4ea00db3997b14246` records the clearances. It points P05's existing clearances at C01's re-measured 186fa34 fixtures (evidence `19b6b496-bc15-4466-85fc-548fcb23e053`) and cites `fixtures/selection/env-model-120x40.json` for `ANTHROPIC_MODEL` (wave 4 finding 3).
    - `e4ee13e4d5a17912e02d1b8212d939c9fd668c10` adds the failing tests.
    - `84864e24c84a126695b54b0931d540360697b0bf` is the implementation.
    - The commit that adds this comment records the delivery.
    - The branch starts at `0977fe5` (P01 wave 5, not integrated), and main at `60fc892` is its ancestor.
  - Design:
    - Selecting the Model: `main` reads `ANTHROPIC_MODEL` (project env over the process env) before configuring the Anthropic adapter, which now takes the Model as a parameter.
    - Check order in print mode: the input errors (creating `ryuzi/`), then the `--output-format=stream-json` check (creating `ryuzi/`), then ADR 0020's line for a missing Model (nothing created, nothing sent), then an unusable Provider setting (`ryuzi: unsupported invocation`, nothing created).
    - The JSON result reports `maxOutputTokens` 0. `domain::turn::Reply` no longer carries the request's `max_tokens`, which resolves the wave 4 Standards note.
    - The print grammar:
      - It reads `-p` (repeatable) or one `--print`, at most one prompt argument, and `--output-format` and `--input-format` with a value each, in any order.
      - Each value is checked against its choices as it is read, so the first invalid or missing value is reported first.
      - It refuses the forms the fixtures leave out, listed under Unverified.
      - The stdin-dependent `cleared()` check is gone, so the argument and stdin are always joined (argument, LF, stdin, leaving out an empty part).
      - `-p --input-format stream-json` is refused at start-up with its message and no temporary entry, as the fixture shows. The comparator's profile writes there are not compared. `-p --output-format stream-json` is refused after the input checks.
    - The temporary root comes from `RYUZI_TMPDIR`, then TEMP, then TMP on Windows, with an empty value counted as unset and the standard library's lookup as the fallback. The single helper is in `src/adapters/output/temporary.rs`, and P02's shell and the hidden options' start-up use it.
  - Tests:
    - New: `print_without_a_model_names_the_ways_to_configure_one`, `print_argument_forms_answer_as_measured`, `print_joins_the_argument_and_stdin`, `print_input_and_value_errors_as_measured` and `print_temporary_root_follows_ryuzi_tmpdir_then_temp_then_tmp`.
    - Changed: `print_json_result_against_the_mock_provider` now checks ADR 0020's values. `print_boundaries_stay_non_successful_without_a_request` now runs 17 argument lists and 5 Provider settings. The settings are a missing or empty `ANTHROPIC_API_KEY`, a missing `ANTHROPIC_BASE_URL`, and `ftp://` and `https://` base URLs; the lists include format values starting with `-`.
  - Test first:
    - At `e4ee13e` six tests fail for the expected reason. Five get `ryuzi: unsupported invocation` or the wrong stderr: no-model, forms, join and input errors, plus the temporary root, where `ryuzi/` is missing under TEMP. The sixth is the JSON result, where `maxOutputTokens` is 32000 against 0.
    - The boundary test passes, as pins do. All pass at `84864e2`.
  - Checks at `84864e2`, with `RYUZI_TEST_ROOT`, TEMP and TMP under the probe root:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes in the dev and release profiles: 58 unit tests, then `cli_root` 22, `cli_version` 1, `print` 15 (1 ignored), `terminal_help` (10 ignored) and `terminal_shell` 1 (10 ignored).
    - The ignored lanes pass: `terminal_shell` 10/10, the regression lane for the shared temporary helper; `terminal_help` 10/10; and the live `print` lane 1/1 against the local Ollama server.
    - No tool under `tools/` changed.
  - Parity, evidence `cb808d5c-4838-4084-9856-fbab0d03f153`, with a harness adapted from `82576cf7`'s:
    - Binaries: Ryuzi release and debug, and `tools/mock-provider`, were built from `84864e2` with `--locked` into scratch targets outside the repository. The comparator's sha256 was `22c67de3…a9a` before the first probe and after the last.
    - Environment: built from scratch, the same on both sides, and `ANTHROPIC_MODEL=claude-opus-5-5` set on both sides except in the no-model cases. The refusing proxy on the node's assigned port was never contacted. The dummy key was used, with a fresh mock per run.
    - Directories: fresh per-run directories under a probe root outside the account's home, with HOME, USERPROFILE, `CLAUDE_CONFIG_DIR`, `RYUZI_CONFIG_DIR`, the cwd, TEMP, TMP and app data inside. The clean ancestor check ran before each batch and each run.
    - Isolation: each process ran in a kill-on-close job and held one process. Credential Manager target names were unchanged, 41 and 41, in all six batches.
    - The comparator ran the 52 cases twice. They are the fixture cases of `prompt-argument-and-text-formats`, `print-long-name-and-repeat`, `option-orders-and-repeats`, `argument-and-stdin-join`, `input-and-value-errors` (other than the environment and closed-stderr cases) and `temporary-directory-order`, plus `json-result`, 8 no-model cases and 14 compositions the grammar answers that no fixture lists. Every run that names a fixture agrees with it.
    - Ryuzi release ran them twice and Ryuzi debug once. The 49 cases other than ADR 0020's deviation match in all 147 pairs. The comparison covers stdout and stderr bytes, exit status, request count, method, path, model and stream, and the last user text block byte for byte, for example `" \t \nReply with one line.\n"`. It also covers workspace, home and app data (empty) and the temporary directories (`claude/` mapped to `ryuzi/`, the fswatch probe left out per ADR 0015), plus process counts.
    - The JSON results are equal key for key, and in order at every level, once ADR 0020's values replace the comparator's catalog values. Timings and UUIDs are normalized.
    - The temporary root:
      - `ryuzi/` appears where `claude/` does: under TEMP when TEMP and TMP differ; under TMP alone; and under `RYUZI_TMPDIR` where the comparator has `CLAUDE_CODE_TMPDIR`.
      - With `CLAUDE_TMPDIR` passed unchanged, neither side moves.
    - ADR 0020's deviation: without a Model, the comparator answers `-p` on stdin, `-p "<prompt>"` and its JSON form with its built-in default. Ryuzi writes `Error: No model is configured. Pass --model, set "model" in settings, or set ANTHROPIC_MODEL.`, exits 1, sends nothing and leaves no entry, in all 9 runs. Without a Model, the input errors, the stream-json errors and the invalid format still match the comparator, so they are reported first.
    - Ryuzi release and debug refused all 22 boundary cases with exit 1, `ryuzi: unsupported invocation` and LF, empty stdout, no request and no entry. These are pinned refusals, not parity.
    - Live (S6): Ryuzi release ran against `http://127.0.0.1:11434` with `qwen3:0.6b`, NO_PROXY including 127.0.0.1, thinking disabled and its own identity. A text prompt, an arithmetic prompt (`2 + 3 = 5`) and a JSON prompt each exited 0 with a non-empty one-line reply and empty stderr. The JSON result has ADR 0020's values, with `modelUsage` keyed by `qwen3:0.6b`. The same invocation without a Model wrote ADR 0020's line and sent nothing. The Ollama log shows three `POST /v1/messages` answered 200. The `ryuzi-ollama` container was only read.
    - Observed timings, not compared: the comparator took 0.425-1.296 s for answered runs and 0.114-0.315 s for refused ones; Ryuzi release took 0.012-0.016 s and 0.008-0.019 s; live runs took 0.134-2.201 s (evidence `cb808d5c`).
    - Redaction: a scan of all 1928 files for the account name, computer name and home path, plus a search for tokens and `C:\Users` paths, found nothing. Nothing was replaced, as the capture's REDACTIONS.md records.
  - Unverified:
    - The grammar's compositions beyond the 14 that were compared, for example longer `-p` repeats or a prompt between format options. The rule that composes them is commander's as the fixtures show it, but only those 14 were measured.
    - The forms that stay pinned:
      - `--print` repeated, with `-p`, or with JSON;
      - two different output formats;
      - a repeated `--input-format`;
      - stream-json in any other list, and the stream-json formats themselves;
      - `--option=value` and the `--` separator;
      - more than one prompt argument;
      - a prompt that may name a command;
      - `--model` and the `model` setting;
      - format values starting with `-`.
    - The Provider settings this build cannot use. With no key, the comparator prints `Not logged in · Please run /login`; with an `ftp://` base URL it prints `ERR_INVALID_ARG_VALUE` after 174-190 s. Ryuzi's wording for a missing key belongs to M2 and ADR 0002, and the `ftp://` case to the retries (P08, P10) and ADR 0021. They stay pinned, now with tests.
    - The temporary root:
      - with neither TEMP nor TMP set (the fixture did not run it);
      - with empty, relative or missing values (Ryuzi counts an empty value as unset and creates a missing root);
      - on platforms other than Windows.
    - The closed-stderr input error is still covered by `print_no_input_with_stderr_closed`, not by this differential.
    - The comparator's profile and session files: Ryuzi writes no profile in print mode.
    - Request body fields beyond those compared.
    - The earlier list: stdin that stays open or is a terminal, the stdin size limit, HTTP timeouts, retries and stream errors, non-UTF-8 input and argv, Unicode whitespace beyond the measured set, and closed output streams.
  - Notes for the owner:
    - ADR 0004 maps both `CLAUDE_CODE_TMPDIR` and `CLAUDE_TMPDIR` to `RYUZI_TMPDIR`, but `fixtures/print/temporary-directory-order.json` shows that the comparator's `CLAUDE_TMPDIR` moves nothing. Ryuzi reads only `RYUZI_TMPDIR`, which matches the fixture. ADR 0004's mapping for `CLAUDE_TMPDIR` needs reconciling.
    - ADR 0019 could cite `fixtures/print/temporary-directory-order.json` for the TEMP-before-TMP order.
    - The compatibility register was not updated in this cycle.
    - `print::run` still orders the input checks, the temporary-directory effect, the Provider call and the output in the input adapter. The wave 4 layout note stands.
    - The branch builds on the unintegrated P01 wave 5 branch (`0977fe5`).
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, workflow under owner delegation: verified delivery of P05 cycle 2 (wave 5) on `p05/w5-p05-no-model-line-and-print-forms` at `ffc803af19438a311db3de7655745f20f6cba205`, whose code is `84864e24c84a126695b54b0931d540360697b0bf`. The Parity, Standards and Spec checks of this workflow passed. Parity matched all 12 P05 clearance entries: ADR 0020's no-model line is the recorded deliberate difference, and the boundaries are pinned refusals, not parity. Standards and Spec approved with minor findings only. Both Delivery boxes stay checked: each wave 5 entry was compared at its seams and matched, and ADR 0020's recorded difference and the pinned refusals were checked against their contracts. This is not integration.
  - Entries, at S1 and S3 against `tools/mock-provider` and at S6 against the local Ollama server:
    - [ADR 0020's no-model line](../clearances/P05-no-model-line.json), ADR 0020's decision rather than parity, with the errors that come first compared byte for byte without a Model;
    - [ADR 0020's JSON values](../clearances/P05-json-result.json);
    - the [print argument forms](../clearances/P05-print-argument-forms.json);
    - the [argument-plus-stdin join](../clearances/P05-argument-and-stdin-join.json);
    - the [input and value errors](../clearances/P05-input-and-value-errors.json);
    - [ADR 0019's temporary root](../clearances/P05-temporary-root.json);
    - the [pinned refusals](../clearances/P05-uncleared-boundaries.json), a pinned contract, not parity;
    - and, re-checked on this code, the wave 4 entries: [stdin text](../clearances/P05.json), [no input](../clearances/P05-no-input.json), [whitespace-only input](../clearances/P05-whitespace-only-input.json), the [invalid formats](../clearances/P05-invalid-formats.json) and the [live smoke](../clearances/P05-live-ollama-smoke.json).
  - Commits:
    - `c0ae2aba317501faed31acd4ea00db3997b14246` records the clearances.
    - `e4ee13e4d5a17912e02d1b8212d939c9fd668c10` adds the failing tests.
    - `84864e24c84a126695b54b0931d540360697b0bf` is the implementation. It is the verified code and carries the git note.
    - `ffc803af19438a311db3de7655745f20f6cba205` records the delivery.
    - The commit that adds this comment records the verified delivery. It also changes the fixed proxy port in the preceding comment to "the node's assigned port".
    - The branch starts at `0977fe5` (P01 wave 5, not integrated), which carries C01 wave 5's fixtures (`b7b881c`, not integrated). main at `60fc892` is its ancestor.
  - Test first, reproduced by the Standards review in a temporary detached worktree and by the Spec review from an archive of `e4ee13e`:
    - At `e4ee13e` exactly six new or changed tests fail, each for the expected reason. The no-model, argument-form, join and input-error tests get `ryuzi: unsupported invocation`. The temporary-root test finds no `ryuzi/` under TEMP when TEMP and TMP differ. The JSON result test finds `maxOutputTokens` 32000 where 0 is expected.
    - The other nine pass, among them `print_boundaries_stay_non_successful_without_a_request`, which pins refusals and so passes either way.
    - All pass at `84864e2`.
  - Checks at `ffc803a`, run independently by the Parity, Standards and Spec checks with `RYUZI_TEST_ROOT`, TEMP and TMP under the probe root:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
    - `cargo test --locked` passes in the dev and release profiles: 58 unit tests, then `cli_root` 22, `cli_version` 1, `print` 15 (1 ignored), `terminal_help` 0 (10 ignored) and `terminal_shell` 1 (10 ignored).
    - The ignored lanes pass: `terminal_shell` 10/10, the regression lane for the shared temporary helper (all three checks); `terminal_help` 10/10 and the live `print` lane 1/1 (Parity).
    - The test root and the temporary directory were empty afterwards. No tool under `tools/` and no dependency changed.
  - Parity, evidence `b04fd304-c892-4e49-9c73-4b0551d441e1`, with the verifier's own harness:
    - Binaries: Ryuzi release and debug were built from `ffc803a` into a separate target directory. The comparator's sha256 was `22c67de3…a9a` before the first probe and after the last.
    - Conditions: a scrubbed environment and fresh home, workspace, profile, app data and temporary directory for every run, under the probe root. Each run had its own loopback mock, and each process started suspended in a kill-on-close job. The refusing logger on the node's assigned port recorded no connection. Credential Manager target names were the same 41 before and after. Every job held exactly one process, none stayed running, and nothing timed out.
    - Totals: 97 cases and 395 runs (134 comparator, 164 Ryuzi release, 97 Ryuzi debug). The 62 cases run on both sides match in all 372 Ryuzi-against-comparator pairs, and every comparator run agrees with its fixture.
    - No-model line: in the three clearance cases (`-p` with the prompt on stdin, `-p "Reply with one line."` and the same with `--output-format json`), all 9 Ryuzi runs write `Error: No model is configured. Pass --model, set "model" in settings, or set ANTHROPIC_MODEL.` and LF to stderr, leave stdout empty and exit 1. The mock records no request, no observed directory gains an entry and no `ryuzi/` appears. The comparator answers with its default `claude-opus-5-5`, matching the fixture's control case: ADR 0020's deliberate difference. Six Ryuzi-only variants, two runs each, give the same line: an empty `ANTHROPIC_MODEL`, an unset key, an `ftp://` base URL, `-p -p`, `--print "<prompt>"`, and a prompt before `-p` with JSON. The errors that come first match byte for byte with no Model on either side, including the `claude/` and `ryuzi/` effects. That covers 8 cases: no input, whitespace on stdin, `-p ""`, a whitespace argument, an invalid `--output-format`, a missing value, stream-json output without `--verbose`, and stream-json input.
    - JSON result: both sides write one compact object and LF, with no CR. The comparator equals the fixture's template. Ryuzi equals the comparator key for key and in order, except ADR 0020's values: `total_cost_usd` and `costUSD` 0, `contextWindow` and `maxOutputTokens` 0, `provider` `"anthropic"` and `costBasis` `"unknown"`. `fast_mode_state` and `fast_mode_disabled_reason` are identical. All 80 `session_id` and `uuid` values over the JSON runs are distinct UUID v4s. The same check passed in the 7 other JSON-output cases.
    - Argument forms: all 11 fixture argument lists match on stdout, stderr and exit status. They also match on the request and on the effects. Each answered list sends one `POST /v1/messages` with model `claude-opus-5-5`, stream true and the fixture's last user text block, and `--output-format nope -p` sends nothing and leaves no entry. 20 further compositions of the verifier's own also match the comparator.
    - Join, input and value errors, earlier entries: the 5 joins (for example the last user text block `" \t \nReply with one line.\n"`), the 7 input and value errors, stdin text, no input, whitespace-only input and both invalid formats match byte for byte, with the request count and temporary entries.
    - Temporary root: the 4 cleared arrangements match, with `CLAUDE_CODE_TMPDIR` on the comparator against `RYUZI_TMPDIR` on Ryuzi. On Ryuzi only, an empty `RYUZI_TMPDIR` falls back to TEMP and an empty TEMP to TMP.
    - Ryuzi's request, checked in every answered Ryuzi run: it sends `User-Agent: ryuzi/0.1.0` and none of the undecided headers (session id, `x-app`, `anthropic-beta`, `anthropic-dangerous-direct-browser-access`, `X-Stainless-*`) and no Connection or Accept-Encoding. Accept, Content-Type, anthropic-version, x-api-key and Host have the comparator's spelling and values, and Content-Length is correct. The target is `/v1/messages`. The body has no system, tools, metadata, `context_management` or `output_config`, and has the provisional `thinking` disabled and `max_tokens` 32000. Ryuzi's profile directory stays empty.
    - Pinned refusals: the 17 argument lists and 5 Provider settings of the boundary record ran in Ryuzi release and debug (44 runs). Each wrote `ryuzi: unsupported invocation` and LF, with empty stdout, exit 1, no request, no entry and no proxy connection. The comparator was not run for them.
    - Live (S6): against `ryuzi-ollama` (Ollama 0.40.21, `qwen3:0.6b`, NO_PROXY including 127.0.0.1), Ryuzi release answered a text prompt, an arithmetic prompt (`2 + 3 = 5`) and a JSON prompt with exit 0 and empty stderr. The JSON result had ADR 0020's values. The no-model run sent nothing, and the container log shows exactly three `POST /v1/messages` answered 200. The container was only used, not changed.
    - Observed timings, not compared (evidence `b04fd304`): the comparator took 0.415-0.452 s for answered runs and 0.106-0.308 s for refused ones; Ryuzi release took 0.009-0.012 s and 0.005-0.008 s, and Ryuzi debug 0.009-0.012 s and 0.005-0.007 s; live runs took 0.301-1.862 s.
    - Redaction: a scan of the capture's 1582 files found nothing, so its REDACTIONS.md records none.
    - Also matched: the implementer's differential `cb808d5c-4838-4084-9856-fbab0d03f153`, against `84864e2`. Its `comparison.json` was checked by the Spec review: 49 cases match in all 147 pairs, the 3 no-model cases show ADR 0020's deviation, 44 boundary runs refuse, and 4 live runs are recorded. Fixture evidence:
      - `19b6b496-bc15-4466-85fc-548fcb23e053`: the re-measured 186fa34 fixtures;
      - `d0908b59-aad5-43af-b005-66a510bd0284`: prompt argument and text formats;
      - `4ed9a150-1c6d-4edb-a929-7da463649cc2`: the print long name and repeat;
      - `2be76b65-8d86-4347-9e6f-464a6a18e2ce`: option orders and repeats;
      - `8ea62b7c-2a5e-41ed-af41-8c56c657e11f`: argument and stdin join;
      - `9efadcd5-35fa-4611-ac3b-5d813259bb81`: input and value errors;
      - `6452795d-8e60-4163-ac56-e7107315e2ec`: temporary directory order;
      - `b3341f5d-a5e7-40e6-b8ef-816a1531c1a7`: whitespace-only input.
  - Reviews: Standards and Spec approved in this workflow with no blocking finding.
    - Standards found the diff within the ticket's entries. The code the change made unused is gone. Terminal and Provider I/O stay in adapters. No new path that handles user input or I/O can panic. The check order matches the fixtures and ADRs 0019 and 0020.
    - Standards found all 12 P05 clearance files valid JSON with the standard keys, and Spec confirmed that every path they cite exists. Standards found no account or host name, machine path, key, raw capture or reference code in the diff.
    - Spec found nothing implemented outside the cleared scope. The header's Integrated line and every gate Status are unchanged.
  - Minor follow-ups for a later cycle or the owner. None was changed in this record.
    - A Model from the `model` setting alone (Spec, and Standards as a known limitation): the code and [P05-no-model-line.json](../clearances/P05-no-model-line.json) give ADR 0020's line, because print mode reads only `ANTHROPIC_MODEL`. This ticket's Blocked-by line and the preceding comment's Unverified list say instead that the `model` setting stays pinned as `ryuzi: unsupported invocation`. ADR 0020 gives the line only without `--model`, the setting and `ANTHROPIC_MODEL`, so telling a user whose settings name a Model that none is configured is one reading of it. The owner should confirm that reading. Then either the ticket and the clearance are brought into agreement, or the settings-model case is pinned. No test or differential covers it.
    - Untested no-model conditions (Standards, Spec): no test sets `ANTHROPIC_MODEL` to an empty value. No test or differential runs without a Model and with an empty key, an unset base URL or an `https://` base URL. Parity's Ryuzi-only runs covered only an empty `ANTHROPIC_MODEL`, an unset key and an `ftp://` base URL, and each gave the line.
    - Model selection sits in `src/main.rs` (Standards). It should move to an application use case when the `--model` and settings cycles add ADR 0020's precedence.
    - The JSON result's `provider` is the literal `"anthropic"` in `src/adapters/input/print.rs` (Standards). It is correct while print mode has only the Anthropic adapter. Once a second Provider can answer print mode, the registry ID must come from the reply or the Provider.
    - `no_model_line()` in `tests/print.rs` reads the expected line from ADR 0020's prose (Standards). If the ADR is reworded, the test panics instead of reporting a behavior mismatch. A test constant, plus one check that the ADR still quotes it, would separate the two failures.
    - ADR 0004 maps `CLAUDE_TMPDIR` to `RYUZI_TMPDIR`, but `fixtures/print/temporary-directory-order.json` shows that `CLAUDE_TMPDIR` moves nothing (Spec, implementer). Parity reconfirmed it as information outside the clearance: with `CLAUDE_TMPDIR` set the same on both sides, both leave their directory under TEMP. ADR 0019 still says no fixture measures the TEMP and TMP order and that the code uses `std::env::temp_dir()`. Both ADRs need reconciling in a Decide phase.
    - The implementer's notes stand: the compatibility register was not updated, and `print::run` still orders the effects in the input adapter (wave 4 layout note).
  - Unverified:
    - Grammar compositions beyond the 14 the implementer compared and the 20 Parity added, for example longer `-p` repeats or a prompt between format options.
    - The pinned forms, which stay unsupported and are not parity claims:
      - `--print` repeated, with `-p` or with JSON;
      - two different output formats;
      - a repeated `--input-format`;
      - stream-json in other lists, and the stream-json formats themselves;
      - `--option=value` and `--`;
      - more than one prompt;
      - a prompt that may name a command;
      - `--model`;
      - format values starting with `-`.
    - A Model from the `model` setting alone, and the no-model conditions named in the follow-ups above.
    - The Provider settings this build cannot use. With no key, the comparator prints `Not logged in · Please run /login`; with an `ftp://` base URL it prints `ERR_INVALID_ARG_VALUE` after 174-190 s (evidence `cb808d5c`). They stay pinned under M2 and ADR 0002, and P08, P10 and ADR 0021.
    - The temporary root:
      - with neither TEMP nor TMP set;
      - with relative or missing values;
      - with empty values on the comparator;
      - on platforms other than Windows.
    - Stderr closed for input errors other than no input, which only `print_no_input_with_stderr_closed` covers.
    - The comparator's profile and session files, and request body fields beyond model, stream and the last user text block.
    - Stdin that stays open or is a terminal, the stdin size limit, HTTP timeouts, retries and stream errors, non-UTF-8 input and argv, Unicode whitespace beyond the measured set, and closed output streams.
  - Notes for the owner:
    - The branch builds on the unintegrated P01 wave 5 branch (`0977fe5`), which must be integrated first.
    - Two `claude.exe` processes, started on 2026-12-05 and 2026-12-06, were running before the implementer's and Parity's runs. Neither run started them, and both left them alone.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-07, integration under owner delegation: `w5/tip` (`4eae552`), which carries `p05/w5-p05-no-model-line-and-print-forms` (`5407a7d`, on top of P01 wave 5) and the [wave 5 report](../waves/w5.md), was merged into `main` with `--no-ff` as `1dcc292f037a8e782a179bba8cf8385d2d809551`, without conflict. On that commit `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass in the root crate (15 `print` tests, 1 ignored), and so do the live print lane, `cargo test --locked -- --ignored`, against the local Ollama server with `qwen3:0.6b` (1/1, the container used as found) and the pseudo-console lanes (10/10 each). fmt, Clippy with `-D warnings` and the tests pass in `tools/conpty-capture` (2/2) and `tools/mock-provider` (13/13).
  - Integrated, delivered and verified at S1 and S3 against `tools/mock-provider` and at S6 against the local Ollama server: wave 5's entries as the Integrated line names them, with the parity check `b04fd304-…` (372/372 Ryuzi-versus-comparator pairs over 62 cases) and the implementer's `cb808d5c-…`; the wave 4 entries were re-checked on this code. ADR 0020's no-model line (all 9 no-model runs) and JSON values are ADR 0020's decision, not parity, and the refusals are pinned, not parity.
  - Accepted with the integration (wave 5 report, findings 5, 6 and 9): this ticket's Blocked-by line and the preceding comments say a Model from the `model` setting alone stays pinned as `ryuzi: unsupported invocation`, while the code and [P05-no-model-line.json](../clearances/P05-no-model-line.json) give ADR 0020's line, which ADR 0020's Consequences support; aligning the line is an owner edit the report lists. Also accepted: grammar compositions beyond the 34 compared, model selection in `src/main.rs`, `provider` as a literal, and the no-model test reading ADR 0020's prose. ADR 0004's `CLAUDE_TMPDIR` mapping waits for D22, and ADR 0019's text for an owner edit. Carried from wave 4: no HTTP timeouts, a stdin read error reported as empty input, and argv-only refusals that wait for stdin's EOF.
  - Whether `--model`, the `model` setting in print mode, the stream-json formats and closed stderr for other diagnostics belong to M1 is D26 (wave 5 report), settled by [ADR 0028](../../../docs/adr/0028-close-m1-with-p01-cycle-6-and-p05-cycle-3.md). P05's M1 scope is its delivered entries plus cycle 3: `--model` and the `model` setting in print mode (ADR 0020), and closed stderr for its other diagnostics. The stream-json formats move to [P08](22-stream-an-anthropic-reply.md) in M2, so cycle 3 restates `P05-uncleared-boundaries.json`'s "whose records P18 owns" to name P08. ADR 0004's `CLAUDE_TMPDIR` mapping is settled by [ADR 0024](../../../docs/adr/0024-map-only-claude-code-tmpdir-to-ryuzi-tmpdir.md): only `CLAUDE_CODE_TMPDIR` maps to `RYUZI_TMPDIR`, which the code already follows.
  - Still unverified: the items in the preceding Unverified list.
