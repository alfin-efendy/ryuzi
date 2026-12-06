# P05: Read and emit a single print result

ID: P05

Status: ready-for-agent

Milestone: M1

Families: F01

Seams: S1, S3

Requires gates: D0

Predecessors: P01

Clearance: recorded

Integrated: pending

Blocked by: none for the recorded entries: [`-p` with the prompt on stdin](../clearances/P05.json), [`-p "<prompt>" --output-format json`](../clearances/P05-json-result.json), [`-p` with no input](../clearances/P05-no-input.json), [`-p` with whitespace-only input](../clearances/P05-whitespace-only-input.json), [`-p --output-format nope` and `-p --input-format nope`](../clearances/P05-invalid-formats.json) and the [live smoke against the local Ollama server](../clearances/P05-live-ollama-smoke.json) (S6). Each runs with the model configured from `ANTHROPIC_MODEL`; the model Ryuzi uses when none is configured has no decision and stays a non-successful boundary. Every other print invocation ([P01: Query the native CLI](16-query-the-native-cli.md) for the CLI entries) requires its own scoped cycle and accepted M0 contract. Until then, it stays non-successful with `ryuzi: unsupported invocation`, no request and no entry, as the [print boundaries](../clearances/P05-uncleared-boundaries.json) pin.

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
