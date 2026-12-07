# P05: Read and emit a single print result

ID: P05

Status: ready-for-agent

Milestone: M1

Families: F01

Seams: S1, S3

Requires gates: D0

Predecessors: P01

Clearance: recorded

Integrated: 3dbc9eaa57ea36e1749c273746d1bb39b54a0ba9 for `-p` with the prompt on stdin, `-p "<prompt>" --output-format json`, `-p` with no input, `-p` with whitespace-only input, `-p --output-format nope` and `-p --input-format nope`, each with the model configured from `ANTHROPIC_MODEL` as its clearance scopes it, and the live S6 smoke against the local Ollama server, with the 20 refused argument lists pinned (a boundary, not parity). `-p` with no configured model ([ADR 0020](../../../docs/adr/0020-require-a-configured-model-in-print-mode.md)) and every other entry: pending.

Blocked by: none for the recorded entries: [`-p` with the prompt on stdin](../clearances/P05.json), [`-p "<prompt>" --output-format json`](../clearances/P05-json-result.json) with [ADR 0020](../../../docs/adr/0020-require-a-configured-model-in-print-mode.md)'s values, [`-p` with no input](../clearances/P05-no-input.json), [`-p` with whitespace-only input](../clearances/P05-whitespace-only-input.json), [`-p --output-format nope` and `-p --input-format nope`](../clearances/P05-invalid-formats.json), the [live smoke against the local Ollama server](../clearances/P05-live-ollama-smoke.json) (S6), and, in wave 5: [ADR 0020's no-model line](../clearances/P05-no-model-line.json), the [print argument forms](../clearances/P05-print-argument-forms.json) (`-p "<prompt>"` with text output, the explicit text formats, `--print`, `-p -p`, a prompt before `-p`, a reordered or repeated `--output-format json`, and `--output-format nope -p`), the [argument-plus-stdin join and JSON with the prompt on stdin](../clearances/P05-argument-and-stdin-join.json), the [input and value errors](../clearances/P05-input-and-value-errors.json) (`-p ""`, a whitespace argument with JSON, the missing values and the two stream-json requirement errors), and [ADR 0019's temporary root](../clearances/P05-temporary-root.json). Each answered entry runs with a Model configured from `ANTHROPIC_MODEL`. Every other print invocation ([P01: Query the native CLI](16-query-the-native-cli.md) for the CLI entries) requires its own scoped cycle and accepted M0 contract: the stream-json formats themselves, `--model` and the `model` setting in print mode, a missing credential and a non-`http` base URL among them. Until then, it stays non-successful with `ryuzi: unsupported invocation`, no request and no entry, as the [print boundaries](../clearances/P05-uncleared-boundaries.json) pin.

## Delivery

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
