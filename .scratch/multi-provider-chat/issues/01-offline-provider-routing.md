# Prove provider routing and consent offline

ID: P06

Status: ready-for-agent

Milestone: M2

Families: F04, F05; F09 for the model origin display (ADR 0018)

Seams: S1, S2, S3

Requires gates: D0, M1

Predecessors: none

Clearance: recorded

Integrated: pending

Blocked by: D0, M0 (F04–F05 contracts), M1. The M1 item is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md): M1's Status no longer holds this ticket back, and its clearance names the M1 shell it builds on. Disposition per entry (2026-12-07, workflow under owner delegation): D0 is approved for all eight. M1: every entry builds on P04's branch `p04/w7-p04-slash-menu-and-mentions` at `3c7360c`, which passed its checks in wave 7; its integration is pending. M0: each entry is cleared on the fixtures and accepted ADRs its clearance lists, with no open C-track measurement in its scope:
- [P06.json](../../full-product/clearances/P06.json) (scenario): ADR 0001, 0007, 0008, 0010, 0014, 0020, 0021; C04's login, env-model and picker fixtures. Bare /login, bare /model and credential entry wait for C04's picker and login contracts (P07, P12).
- [P06-consent-confirmation.json](../../full-product/clearances/P06-consent-confirmation.json): the design's routing table and the picker fixture's confirmation pattern.
- [P06-selection-states.json](../../full-product/clearances/P06-selection-states.json): the design's routing table; ADR 0010 part 2.
- [P06-cli-resolution.json](../../full-product/clearances/P06-cli-resolution.json): ADR 0001, ADR 0010 part 3, ADR 0020; the launch-model-flag fixture.
- [P06-dispatch-restriction.json](../../full-product/clearances/P06-dispatch-restriction.json): ADR 0007 and the design's history dispatch rule.
- [P06-chunk-stream.json](../../full-product/clearances/P06-chunk-stream.json): C05's stream-two-chunks fixture; interrupts and retries stay with C05's open items (P08, P10).
- [P06-model-origin-display.json](../../full-product/clearances/P06-model-origin-display.json): C09's model-origin-display fixture, ADR 0005 and ADR 0018.
- [P06-offline-tests.json](../../full-product/clearances/P06-offline-tests.json): test infrastructure, no comparator contract.

Contract tracks: [C04](../../full-product/issues/04-characterize-provider-access-and-selection.md), [C05](../../full-product/issues/05-characterize-turn-streaming-and-interruption.md) and, for the model origin display, [C09](../../full-product/issues/09-characterize-settings-and-policy.md). Use the [delivery map](../../../plans/README.md) to check the prerequisites. Each entry's clearance is recorded under Blocked by above. Exercise the [multi-provider acceptance scenario](../spec.md) by recording requests at each Provider, not just reading UI labels.

## Implementation scope

Extend M1's `ryuzi` binary, command registry and Ratatui shell; do not create a parallel test-only CLI. Keep Session and model-selection rules in the domain and dispatch checks in the application use cases shared by all input adapters. Inject two deterministic Provider adapters and an in-memory credential store for tests. Fixtures must not appear as live Providers or require real keys.

## Acceptance checks

- Drive `/login`, `/model`, consent, and prompt submission through the same application path used by the terminal. The scenario's chat destinations, in order, are Anthropic, Anthropic, OpenAI.
- Assert both branches of the confirmation: while pending or after cancellation the previous selection (including none) is unchanged; after acceptance the new Model is active. None of these actions sends chat content. Inspect the next request to verify its recipient and Conversation History.
- Cover an empty Session with and without an available Default Model, an empty-history Provider switch, and a same-Provider change. With existing history, remove the active credential or Model, then log in to a second Provider with a default: no auto-selection or content transfer. Cancelling a subsequent selection leaves the Active Model unset.
- Give both catalogs the synthetic ID `org/model`. A bare `--model org/model` must fail without changing the selection or sending a request. The qualified form `--model provider-b::org/model` selects one Provider and transmits only `org/model` on authorized submission. Include a model ID containing `::` to catch splitting the suffix twice. A headless choice without required consent must fail without sending history.
- After confirming a transfer, inject manual/automatic compaction, suggestion, fallback and delegated dispatch intents before the next prompt: both adapters record zero Session payloads. A same-Provider model change cannot release the wait. The first permitted transfer is the explicitly submitted prompt to the selected Provider; even afterward a helper targeting the other Provider is denied. Use synthetic intents, not a live task or compaction engine.
- Release one stream chunk at a time. Use a Ratatui test backend to verify the first chunk is visible before the final chunk arrives and the completed stream yields one reply.
- Show the Active Model and where it came from, moved here from P02 entry 7 by [ADR 0018](../../../docs/adr/0018-show-the-model-origin-with-the-active-model.md). Compare with the [model origin display](../../../fixtures/terminal/model-origin-display.json) (evidence `f5ede7c0-32b8-426b-91ee-f703951bfcf0`): the effective model on header row 2, the `1 more notice hidden (ctrl+o to expand)` row when the project file supplies the model, and the Ctrl+O view naming the file (`.ryuzi/settings.json`, ADR 0005). With `--model` or `ANTHROPIC_MODEL` no origin notice appears ([environment model](../../../fixtures/selection/env-model-120x40.json)). The model is shown as its ID, unchanged (ADR 0001).
- With dependencies cached, `cargo test --offline` must pass without provider credentials. Real HTTP requests, Windows credential persistence, and live parity checks are separate work.

## Comments

- 2026-12-08, workflow under owner delegation: the eight cleared entries pass on `p06/w7-p06-offline-routing-and-consent`, built on P04's `p04/w7-p04-slash-menu-and-mentions` at `3c7360c`. This is not integration.
  - Commits:
    - `ca0333e` (clearances and this ticket's Clearance and Blocked by);
    - `100c3fa` (failing tests, with the new types and the shell's wiring in place and the routing, consent, dispatch and conversation bodies left as `todo!()`);
    - `2f68a3e` (implementation).
  - Test first: at `100c3fa`, 30 of the 193 unit tests failed, each with 'not yet implemented: P06' or, for the adoption tests, a login that only added access. 21 of the 25 print tests failed there too, because print mode's model choice reached the stubbed resolution. The Anthropic adapter's streaming test and the composer's submit test were written with their code and passed there. The pseudo-console tests were not run at `100c3fa`.
  - Checks at `2f68a3e`:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass;
    - `cargo test --locked`: 193 unit, 23 cli_root, 1 cli_version, 25 print (1 ignored) and 1 terminal_shell tests pass;
    - `cargo test --offline --locked` with every ANTHROPIC_*, OPENAI_*, CLAUDE*, AWS_* and GOOGLE_* variable removed: the same;
    - the pseudo-console lane (`-- --ignored`, serial lock) on the same source: terminal_composer 8, terminal_discovery 8, terminal_exit 5, terminal_help 11, terminal_model 3 and terminal_shell 11 pass. The composer's editing tests changed with this ticket: Enter now submits, and with no Active Model the prompt is echoed with the no-model row and nothing is sent.
  - Differential: evidence `4732bd02-3b6b-4d20-b5b0-cdd6bd633eed` (both targets: five origin cases, /model with a prompt, two prompts, and a one-line and a two-line stream released part by part, two runs each; the comparator alone: two key-order cases) and `9073b279-a8ab-44a8-8a15-b92411b8c6d4` (the comparator: /model over a project file and with an unknown ID). The comparator's sha256 matched its pin before the first probe and after the last; no probe used the proxy, a non-loopback address or the credential store.
    - Matched, within the clearances' narrowings: header row 2, the origin notice on row 5, the Ctrl+O view's rows and no notice from the local or user file, --model or ANTHROPIC_MODEL; the /model echo and result rows; the prompt, reply and completion rows; the second request's history; the stream's order (token count before any reply text, the reply at its block's end, then the completion row).
    - Not matched and narrowed: the key order of a rewritten user settings file. The comparator puts the keys it knows first, in its own order, so `{"theme", "model"}` is saved as `{"model", "theme"}`; Ryuzi keeps the file's order. Queued for C09. The spinner's tip row on a long Turn (bundled text) is also narrowed.
    - Deliberate (ADR 0001, ADR 0007): the model shown as its ID, Ryuzi's own spinner verbs, no validation request on /model, and no title request.
    - Entries 2 to 5 route between two Providers, which the comparator does not have: they are checked at S3 only. Entry 8 has no comparator contract.
  - Open, each its own entry: bare /login, /logout and /model; credential entry; interrupts and queued prompts; error displays; the hidden-notice row (unreachable until Ryuzi shows a notice before the origin notice); the detailed view's other keys; and the classic renderer's conversation rows.
  - Redaction: a second scan, ignoring letter case, found the host name in lower case in both evidence directories (boot records and session files) and replaced it with `<host>`, recorded in each REDACTIONS.md.
- 2026-12-08, workflow under owner delegation, review round on `7d77bab`. The standards and spec reviews found that a prompt joined the Session only when its reply completed. So `/model` to another Provider during the first Turn switched without the consent panel, and the next prompt carried the first exchange there. `/logout` and `/login` during the first Turn adopted a Default Model. A consent asked during a later Turn left the exchange in flight out of its count. Fixed on the same branch, still built on P04's `3c7360c`. This is not integration.
  - Commits:
    - `f6bfee4`: no change in behaviour. `Outgoing` names a checked request in place of `Turn`; the selection wording moved to the input adapters (`selection.rs`) and the recording adapters to `adapters/output/recording.rs`; the shell's save of the model setting is injected; the Turn starts in the Session at submission. 195 unit, 23 cli_root, 1 cli_version and 25 print tests passed there.
    - `703784f`: failing tests.
    - `5ba1727`: the fix.
    - `5f1a279` and `e81a406`: a failing test for a spinner row this round's differential found, and its fix.
  - Test first:
    - At `703784f`, 14 of the 212 unit tests failed: four domain, four S3 and six Ratatui tests. The reviewed bypass reproduced there as 'Set model to openai-default and saved as your default for new sessions', with no panel.
    - Passing there, as coverage only: the failed first Turn, the removed Model followed by a second login, `set_model_in` and the wording of an unsaved model.
    - Written with the fix: the stale count case (`a_switch_while_a_later_reply_streams_waits_and_then_counts_that_exchange`, which fails with the wait rule disabled) and the pseudo-console `--model` with no Provider configured.
    - At `5f1a279`, the timer test failed at 16 001 ms: 'Working…' with no '(16s)'.
    - `703784f` and `5f1a279` are not rustfmt-clean; the commit after each formats it.
  - Checks at `e81a406`:
    - `cargo fmt --check` and `cargo clippy --offline --all-targets --locked -- -D warnings` pass;
    - `cargo test --offline --locked` and `cargo test --locked`, with every provider variable removed and RYUZI_TEST_ROOT, TEMP and TMP under the probe root: 214 unit, 23 cli_root, 1 cli_version, 25 print (1 ignored) and 1 terminal_shell tests pass;
    - the pseudo-console lane (`-- --ignored`, serial lock), with the harness's proxy at a refusing guard on 127.0.0.1:19190: terminal_composer 8, terminal_discovery 8, terminal_exit 5, terminal_help 11, terminal_model 4 and terminal_shell 11 pass. The guard logged no request.
  - Differential: evidence `a5b6d270-b4d8-4d9c-af9d-9c0c4383155f` holds the Ryuzi side run again at `e81a406`, with the debug binary reporting that commit: the five origin cases, /model with a prompt and two prompts once each, and the one-line and two-line streams twice each. It is compared with the comparator's runs in `4732bd02-3b6b-4d20-b5b0-cdd6bd633eed`; the comparator was not run again. Its sha256 matched the pin before the first probe and after the last. No probe sent a request through the proxy, reached a non-loopback address or added a credential. The last round's Ryuzi runs in `4732bd02` were made from the source of `2f68a3e`; the next commit, `7d77bab`, changed records only.
    - Matched, within the clearances' narrowings: the same rows as in the last round, step by step for the origin, /model and two-prompt cases. The Ryuzi screens at `e81a406` equal those of `2f68a3e` except on the spinner row: its frame cell, which the comparison normalizes, and the timer below.
    - Found and fixed: before the first text part, the comparator's spinner row shows the elapsed seconds once more than 16 s have passed ('(19s)' to '(24s)' in claude-b-stream-one-line run 2; its bundle's rule, static reading). Ryuzi showed none, also in the last round's runs. Since `e81a406` it does (18 to 28 s observed). The probe reaches the stream's events later on Ryuzi (the first part at 32 s against 14 to 28 s), so this cell is compared by its rule, not step by step.
    - Narrowed: a Turn of a minute or more. Ryuzi's paced runs reached 64 to 65 s, and the comparator's bundle writes minutes as '<m>m <s>s' (static reading); no comparator run reached a minute.
  - Narrowed this round, each in its clearance:
    - P06.json: /model's row when the user settings file cannot be saved (the comparator's wording, static reading, not compared); the row the comparator adds when ANTHROPIC_MODEL is set (not shown); commands during a Turn.
    - P06-consent-confirmation.json: Up and Down wrap (Ryuzi's own); Ctrl+C, Ctrl+D and the option numbers do nothing in the panel.
    - P06-chunk-stream.json: the spinner's frames (static reading) and its 120 ms period (Ryuzi's own); the tip row with its observed timing; the failed Turn's error row.
    - P06-model-origin-display.json: Ctrl+C, Ctrl+D and paste in the detailed view.
  - Queued for characterize:
    - C04: /model's result row and the pin row (evidence `9073b279-a8ab-44a8-8a15-b92411b8c6d4`, a-project-haiku); /model's row when the user settings file cannot be saved, and the ANTHROPIC_MODEL row (static reading); the confirmation's Up and Down wrap, Ctrl+C, Ctrl+D and the option numbers.
    - C05: the stream's order (the token count before any reply text, the reply at its block's end, then the completion row) and the tip row's timing (evidence `4732bd02`); the spinner's frames, its period, its 16 s timer and the minute format (static reading).
    - C09: the origin notice alone on row 5, with the same layout in the Ctrl+O view (evidence `9073b279`, a-project-haiku); Ctrl+C, Ctrl+D and paste in the detailed view; the key order of a rewritten settings file (queued in the last round).
    - P10, with queueing: /login and /logout during a Turn, which the comparator holds until the Turn ends (static reading).
  - Deferred to M3 (ADR 0010 part 2): the record of a failed Turn, whose prompt is dropped from the Session, and the journal record of a prompt submitted with no Active Model.
  - Narrowed to P08: the failed Turn's error row, a placeholder of Ryuzi's own.
  - For Decide: acceptance checks 6 and 7, and ADR 0018's account of row 9, still read as written before characterization. Their clearances follow the comparator. For check 6, the first part shows as the spinner's token count, not as reply text. For check 7, the origin notice is on row 5 with no hidden-notice row when it is the only notice. Reconciling the checks and ADR 0018 with the cleared entries is left to Decide.
  - Redaction: the export scanned and replaced the account name, the host name and the home path ignoring letter case. It replaced the host name in each run's boot record, as recorded in the evidence's REDACTIONS.md. A second scan of the exported directory, ignoring case, found none of them. The scan list was kept outside the evidence directory and deleted after the scan.