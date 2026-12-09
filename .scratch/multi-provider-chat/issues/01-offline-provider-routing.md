# Prove provider routing and consent offline

ID: P06

Status: ready-for-agent

Milestone: M2

Families: F04, F05; F09 for the model origin display (ADR 0018)

Seams: S1, S2, S3

Requires gates: D0, M1

Predecessors: none

Clearance: recorded

Integrated: 219958a52c8e7c2fbb5ae152d305de3462b49396 for the eight cleared entries: the acceptance scenario through the terminal's own path, the consent confirmation, a reply streamed one part at a time, selector resolution, the selection states, the history dispatch rule, the model origin display and the offline tests, each with the rows its clearance narrows. Acceptance checks 6 and 7, whose wording waits for the follow-up below, and every other entry: pending.

Blocked by: D0, M0 (F04–F05 contracts), M1. The M1 item is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md): M1's Status no longer holds this ticket back, and its clearance names the M1 shell it builds on. Disposition per entry (2026-12-07, workflow under owner delegation): D0 is approved for all eight. M1: every entry builds on P04's branch `p04/w7-p04-slash-menu-and-mentions` at `3c7360c`, which passed its checks in wave 7; its integration is pending. M0: each entry is cleared on the fixtures and accepted ADRs its clearance lists, with no open C-track measurement in its scope:
- [P06.json](../../full-product/clearances/P06.json) (scenario): ADR 0001, 0007, 0008, 0010, 0014, 0020, 0021; C04's login, env-model and picker fixtures. Bare /login, bare /model and credential entry wait for C04's picker and login contracts (P07, P12).
- [P06-consent-confirmation.json](../../full-product/clearances/P06-consent-confirmation.json): the design's routing table and the picker fixture's confirmation pattern.
- [P06-selection-states.json](../../full-product/clearances/P06-selection-states.json): the design's routing table; ADR 0010 part 2.
- [P06-cli-resolution.json](../../full-product/clearances/P06-cli-resolution.json): ADR 0001, ADR 0010 part 3, ADR 0020; the launch-model-flag fixture.
- [P06-dispatch-restriction.json](../../full-product/clearances/P06-dispatch-restriction.json): ADR 0007 and the design's history dispatch rule.
- [P06-chunk-stream.json](../../full-product/clearances/P06-chunk-stream.json): C05's stream-two-chunks fixture; interrupts and retries stay with C05's open items (P08, P10).
- [P06-model-origin-display.json](../../full-product/clearances/P06-model-origin-display.json): C09's model-origin-display fixture, ADR 0005 and ADR 0018.
- [P06-offline-tests.json](../../full-product/clearances/P06-offline-tests.json): test infrastructure, no comparator contract.

Wave 9 cycle (2026-12-09, workflow under owner delegation), seven entries, each cleared on its own file. D0 is approved for all seven, and ADR 0029 covers M1. The cycle builds on P08's wave 9 branch `p08/w9-p08-merge-main-and-verify` at `e92eb24`, which passed its checks there and whose integration is pending with the owner. That branch carries `main` at `c6633a9`, which integrates this ticket's wave 7 branch as `219958a`. Predecessors: none. M0: each entry is cleared on the fixtures and accepted ADRs its clearance lists, with no open C-track measurement in its scope:
- [P06-single-resolver.json](../../full-product/clearances/P06-single-resolver.json): ADR 0036 (D33), ADR 0001, ADR 0010 and ADR 0020; the missing-key case of the print fixture `input-and-value-errors.json`; evidence `9ee8894d`, `b3e62910` and `cf36ea9b`. It restates [P06-cli-resolution.json](../../full-product/clearances/P06-cli-resolution.json) and [P06-selection-states.json](../../full-product/clearances/P06-selection-states.json).
- [P06-login-rule.json](../../full-product/clearances/P06-login-rule.json): ADR 0036 and the design's routing table.
- [P06-print-submit.json](../../full-product/clearances/P06-print-submit.json): P05's print fixtures and P08's stream-json clearances.
- [P06-checks-6-and-7.json](../../full-product/clearances/P06-checks-6-and-7.json): records only, on P06-chunk-stream.json and P06-model-origin-display.json.
- [P06-finding-11.json](../../full-product/clearances/P06-finding-11.json): code and records with no change of behaviour.
- [P06-finding-8.json](../../full-product/clearances/P06-finding-8.json): P05's records only.
- [P06-regression-parity.json](../../full-product/clearances/P06-regression-parity.json): the eight integrated entries' clearances and evidence `cf36ea9b`.

Contract tracks: [C04](../../full-product/issues/04-characterize-provider-access-and-selection.md), [C05](../../full-product/issues/05-characterize-turn-streaming-and-interruption.md) and, for the model origin display, [C09](../../full-product/issues/09-characterize-settings-and-policy.md). Use the [delivery map](../../../plans/README.md) to check the prerequisites. Each entry's clearance is recorded under Blocked by above. Exercise the [multi-provider acceptance scenario](../spec.md) by recording requests at each Provider, not just reading UI labels.

## Implementation scope

Extend M1's `ryuzi` binary, command registry and Ratatui shell; do not create a parallel test-only CLI. Keep Session and model-selection rules in the domain and dispatch checks in the application use cases shared by all input adapters. Inject two deterministic Provider adapters and an in-memory credential store for tests. Fixtures must not appear as live Providers or require real keys.

## Acceptance checks

- [x] Drive `/login`, `/model`, consent, and prompt submission through the same application path used by the terminal. The scenario's chat destinations, in order, are Anthropic, Anthropic, OpenAI.
- [x] Assert both branches of the confirmation: while pending or after cancellation the previous selection (including none) is unchanged; after acceptance the new Model is active. None of these actions sends chat content. Inspect the next request to verify its recipient and Conversation History.
- [x] Cover an empty Session with and without an available Default Model, an empty-history Provider switch, and a same-Provider change. With existing history, remove the active credential or Model, then log in to a second Provider with a default: no auto-selection or content transfer. Cancelling a subsequent selection leaves the Active Model unset.
- [x] Give both catalogs the synthetic ID `org/model`. A bare `--model org/model` must fail without changing the selection or sending a request. The qualified form `--model provider-b::org/model` selects one Provider and transmits only `org/model` on authorized submission. Include a model ID containing `::` to catch splitting the suffix twice. A headless choice without required consent must fail without sending history.
- [x] After confirming a transfer, inject manual/automatic compaction, suggestion, fallback and delegated dispatch intents before the next prompt: both adapters record zero Session payloads. A same-Provider model change cannot release the wait. The first permitted transfer is the explicitly submitted prompt to the selected Provider; even afterward a helper targeting the other Provider is denied. Use synthetic intents, not a live task or compaction engine.
- [x] Release one stream part at a time. On a Ratatui test backend, verify that the first part shows before the last one arrives as the spinner row's `↓ <N> tokens`, that no reply text is drawn before its text block ends, and that the completed stream yields one reply. This follows the characterized contract ([stream with two chunks](../../../fixtures/terminal/stream-two-chunks-120x40.json): `firstChunkVisibleBeforeFinal` is false; [P06-chunk-stream](../../full-product/clearances/P06-chunk-stream.json)).
- [x] Show the Active Model and where it came from, moved here from P02 entry 7 by [ADR 0018](../../../docs/adr/0018-show-the-model-origin-with-the-active-model.md). Compare with the [model origin display](../../../fixtures/terminal/model-origin-display.json) (evidence `f5ede7c0-32b8-426b-91ee-f703951bfcf0`) as [P06-model-origin-display](../../full-product/clearances/P06-model-origin-display.json) reads it:
  - the effective model on header row 2;
  - when the project file supplies the model and the origin notice is the only notice, that notice on row 5 (`▎ Using <id> (from .ryuzi\settings.json) · /model`, ADR 0005), in the composer and in the Ctrl+O view. There is no `1 more notice hidden (ctrl+o to expand)` row: the comparator adds it only below its auto-mode notice;
  - with `--model`, `ANTHROPIC_MODEL` ([environment model](../../../fixtures/selection/env-model-120x40.json)), the local file or the user file, no origin notice.

  The model is shown as its ID, unchanged (ADR 0001).
- [x] With dependencies cached, `cargo test --offline` must pass without provider credentials. Real HTTP requests, Windows credential persistence, and live parity checks are separate work.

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
- 2026-12-08, workflow under owner delegation, fix round on `555acf3` for the independent verification's findings (evidence `9ee8894d-0f40-4e93-ae0e-7eb65adb07fa`). Still built on P04's `3c7360c`. This is not integration.
  - Findings:
    - Entry 4 (P06-cli-resolution): `--model <id>` with no usable Provider (no key, or an https base URL) ended the launch with exit 1, where the comparator opens its shell and exits 0. The shell registered the Anthropic adapter only with a key and a plain http base URL, and resolved the launch's Model among Providers with access only.
    - Entry 7 (P06-model-origin-display): with no key, the project file's Model showed no row 2 label and no origin notice. Same cause.
    - Entry 6 and across entries: the comparator's resume hint after exit was not narrowed.
    - Also: the minute format now has comparator evidence ('(1m 1s · ↓ 3 tokens)' and 'Cogitated for 1m 1s', claude-b-stream-one-line run 1).
  - Commits:
    - `feb3d73`: failing tests.
    - `e413f0f`: the fix. The shell always has the environment's Anthropic adapter (`Anthropic::new`); without a key it gives no access, and with a base URL this build cannot reach, a request fails before anything is sent. The launch's configured Model resolves among the Providers with access, then among the chat's other Providers (`Chat::configure`, `Chat::resolve_configured`). It is labelled 'API Usage Billing' while it has no credential. A prompt to it is refused with 'Not logged in · Please run /login' (`Denied::NotLoggedIn`), and a later login keeps it. /model and print mode are unchanged. The elapsed time is written '<m>m <s>s' from a minute on, with hours and days beyond.
    - This commit: the clearances and this comment.
  - Test first: at `feb3d73`, 4 of the 218 unit tests failed, each for the reason it names: the domain's and the Chat's configured-Model tests (the ID did not resolve to the Provider without access), the Ratatui shell's (row 2 the logo alone) and the duration test ('60s' for 60,000 ms). The pseudo-console tests were not run at `feb3d73`; the failure they cover is in evidence `9ee8894d` (ryuzi-x-model-no-key: exit 1 at 37 ms).
  - Checks at `e413f0f`:
    - `cargo fmt --check` and `cargo clippy --offline --all-targets --locked -- -D warnings` pass;
    - `cargo test --offline --locked` and `cargo test --locked`, with every provider variable removed and RYUZI_TEST_ROOT, TEMP and TMP under the probe root: 219 unit, 23 cli_root, 1 cli_version, 25 print (1 ignored) and 1 terminal_shell tests pass;
    - the pseudo-console lane (`-- --ignored --test-threads=1`, serial lock), with the harness's proxy at a refusing guard on 127.0.0.1:19190: terminal_model 5, terminal_shell 11, terminal_composer 8, terminal_discovery 8, terminal_exit 5 and terminal_help 11 pass. The guard logged no request.
  - Differential: evidence `b3e62910-7893-4e11-94e4-2ef709f620f0`, with Ryuzi's debug binary reporting `e413f0f`. The comparator's sha256 matched the pin before the first probe and after the last. The whole batch held the serial lock. No probe sent a request through the proxy, reached a non-loopback address, added a credential or left a process.
    - Ryuzi's side of x-model-no-key, x-model-https-url and x-origin-project-no-key, compared with the comparator's runs in `9ee8894d`: the shell opens with 'claude-haiku-4-5 · API Usage Billing' on row 2, and the project case shows the origin notice on row 5 in the composer and the Ctrl+O view. Both exit 0 after Ctrl+C twice and send nothing. Matched within the narrowings.
    - x-no-key-prompt, new, on both targets: rows 6 and 7 ('❯ Reply with one line.' and '  ⎿ ', a no-break space, 'Not logged in · Please run /login') are identical, and neither target sent a request.
    - x-stream-minute, new, on both targets: the comparator's completion row read 'Brewed for 1m 35s'. Ryuzi's spinner row read '(1m 41s · ↓ 2 tokens)' and its completion row 'Worked for 2m 9s'. These cells are compared by their rule.
  - Narrowed this round, each in its clearance:
    - P06-cli-resolution.json and P06-model-origin-display.json: with no key, the comparator's right-aligned 'Not logged in · run /login' on row 35. After the refused prompt, its composer placeholder 'Once fixed, resend your message'.
    - P06.json and P06-chunk-stream.json: the exit's resume hint ('Resume this session with:' and 'claude [--model <id>] --resume <id>', cursor at row 3), which needs a session transcript (M3: P13, P14), as P03.json narrows it.
    - P06-chunk-stream.json: the comparator's stall row after about 65 s without a stream event ('✻ Waiting for API response · will retry in 3m 53s · check your network'; P08, P10).
  - No longer narrowed: a Turn of a minute or more (P06-chunk-stream.json).
  - Queued for characterize:
    - C04: the login-state notice on row 35 and the composer placeholder after a refused prompt (evidence `9ee8894d` and `b3e62910`); /model with no key, which was not measured on the comparator.
    - C05: the stall row and its retry countdown (evidence `b3e62910`, claude-x-stream-minute); the duration format's hours and days (static reading, not compared).
  - Unverified: hours and days in the duration format, the stall row's timing, and /model without a key on the comparator.
  - Redaction: the export scanned the runs for the account name, the host name, the home path and a list of real-profile terms, ignoring letter case. No run held real-profile content. It replaced the host name in 16 files (boot records and session files), as recorded in the evidence's REDACTIONS.md. A second scan of the exported directory, ignoring case, found none of these values in the captures; the copied driver's `common.py` names the worktree's path, as the earlier driver did. The scan list was kept outside the evidence directory and deleted after the scan.
- 2026-12-07 (UTC; 2026-12-08 at +07:00), workflow under owner delegation: verified delivery of the eight cleared entries on `p06/w7-p06-offline-routing-and-consent` at `bda50d0650eebd92b34184bf8ea20f1ac9114147`, whose code is `e413f0f58b5424ed8a1096fe89d5b94b3194c945` (`bda50d0` changes only records). The Parity, Standards and Spec checks of this workflow passed: Parity matched all eight entries (evidence `cf36ea9b-91af-4e49-8525-f345a1740034`), and Standards and Spec approved with minor findings only. This is not integration.
  - Acceptance checks: 1 to 5 and 8 are now checked. Each entry was compared at its seam and matched, as listed under Parity below. Entries 2, 3, 5 and 8 have no comparator counterpart, because the comparator has no Providers (ADR 0001). They were checked against their clearances at S3, and through the rows they share with fixtures.
    - Checks 6 and 7 stay unchecked. Their entries matched their clearances, but each check as written asks for something neither program does. The review-round comment already left reconciling them to Decide:
      - Check 6 asks for the first chunk to be visible before the final chunk arrives. The stream fixture has `firstChunkVisibleBeforeFinal: false`. Both programs show the first part only as the spinner row's token count, and draw the reply's text at its block's end ([P06-chunk-stream](../../full-product/clearances/P06-chunk-stream.json)).
      - Check 7 names the `1 more notice hidden (ctrl+o to expand)` row for a model from the project file. When the origin notice is the only notice, both programs show it on row 5 with no hidden-notice row. Ryuzi cannot reach that row until it shows a notice before the origin notice ([P06-model-origin-display](../../full-product/clearances/P06-model-origin-display.json)). ADR 0018's account of row 9 has the same gap.

      Decide can check both once their wording follows the cleared entries.
  - Commits. The branch starts at P04's `3c7360cb5faf2db637ff515032d9c9f624949c95`, whose integration is pending, on `main` `b04ea3c70b40baa9b8b2def7db4ab76cf3b28c4b`, which is unchanged.
    - First round, recorded at `7d77bab451a6b247ea31bf9492e7d5ac3ce0b001`:
      - `ca0333e474fc235b60c5a89de0fc9e1e67fb66a3` (clearances);
      - `100c3fa3d663dee9f2f6a450ead46973d9100bde` (failing tests);
      - `2f68a3ee0bfd5d842defcfb2f97c6c0c114f0bd2` (implementation).
    - Review round, recorded at `555acf38b55eac6f1aa2d65df1180a0791d08ee0`:
      - `f6bfee44aea9a539db0befa13e0dcfcc881bc3da` (no change in behaviour);
      - `703784fadddc9450f5896e7248a8068b83707899` (failing tests) and `5ba1727f5b5c2f1834360a42037e34687e09f115` (fix);
      - `5f1a279c60d7b9035d6ec74fa0cb4343012aff81` (failing test) and `e81a406290b03f27d7e9dadb1759aebed4fc8d56` (fix).
    - Fix round, recorded at `bda50d0650eebd92b34184bf8ea20f1ac9114147`: `feb3d7312569a9a3960cb0b61519df3fd931ac30` (failing tests) and `e413f0f58b5424ed8a1096fe89d5b94b3194c945` (fix).
    - The git note on `2f68a3e` carries the verified result. The commit that adds this comment records the delivery.
  - Test first, reproduced by the Standards review in a temporary detached worktree:
    - At `100c3fa`, 30 unit and 21 print tests fail, all through `todo!("P06")` stubs. The print failures are expected, because that commit moved print mode onto the stubbed `choose_headless`.
    - At `703784f`, 14 tests fail; at `5f1a279`, 1 (the spinner's 16 s timer).
    - At `feb3d73`, exactly the 4 named unit tests fail, each for its own reason: header row 2 blank; '60s' instead of '1m 0s'; and `Unknown` instead of `Ambiguous` or `Ok(anthropic)` in the two configured-Model tests.
    - Also at `feb3d73`, under the serial lock and with the harness's proxy at the node's assigned loopback port, the 2 new tests in `tests/terminal_model.rs` fail: the launch ended before the shell opened ('required wait did not match'). The other 3 pass. This supplies the pseudo-console red run that the fix round's comment lists as not run.
    - All of them pass at `bda50d0`.
  - Checks at `bda50d0` (code `e413f0f`), re-run independently. Each check removed every provider and session variable, put `RYUZI_TEST_ROOT`, TEMP and TMP under the probe root, and used a separate build directory:
    - `cargo fmt --check` and `cargo clippy --offline --all-targets --locked -- -D warnings`: clean (Parity, Standards).
    - `cargo test --offline --locked`: 219 unit, 23 cli_root, 1 cli_version, 25 print (1 ignored) and 1 terminal_shell tests pass (Parity, Standards, Spec). `cargo test --locked`: the same (Parity, Standards).
    - The pseudo-console lane (`-- --ignored --test-threads=1`), run by Parity under the serial lock with `RYUZI_TEST_PROXY` at a refusing guard on the node's assigned loopback port: terminal_composer 8, terminal_discovery 8, terminal_exit 5, terminal_help 11, terminal_model 5 and terminal_shell 11 pass, 48 in all. The guard logged no request, and the Credential Manager count did not change. Standards ran terminal_model at `feb3d73` and `bda50d0` (above). Spec ran no pseudo-console test.
    - Standards:
      - The layout and dependency direction follow plans/001-product-design.md. The domain imports only domain code, `application/chat.rs` defines the Provider and CredentialStore ports, and the recording Providers are `#[cfg(test)]`.
      - `Cargo.toml`, `Cargo.lock`, `fixtures/` and `tools/` are unchanged, and `git diff --check` is clean.
      - No `unwrap`, `expect` or panic on paths that user input or I/O can reach.
      - No secrets, account or host names, home paths or reference code in the diff.
    - Spec:
      - The eight clearance files have the fields of `P01.json` plus `builtOn` and `clearedBy`.
      - Every cited path and evidence folder exists, and every test name exists in the code.
      - `plans/README.md`, the ADRs and `main` are unchanged.
      - An in-memory scan of `b3e62910` for the account name, host name and home path found nothing.
  - Parity, evidence `cf36ea9b-91af-4e49-8525-f345a1740034`, an independent check of `bda50d0` (code `e413f0f`). It is separate from the implementer's differentials `4732bd02`, `9073b279`, `a5b6d270` and `b3e62910`, and from the earlier verification `9ee8894d`, whose findings the fix round closed.
    - Setup:
      - Ryuzi was built from the worktree into a separate build directory, and `--version --verbose` reported `bda50d0`.
      - 17 cases ran on each target (34 runs) at 120x40 under identical conditions: a scrubbed environment, fresh run directories, a loopback mock provider, and the refusing proxy at the node's assigned loopback port.
      - The stream cases held the serial lock from 04:13:14 to 04:21:43 (+07:00), with the same `ANTHROPIC_MODEL` on both targets.
    - Entry 1 ([P06](../../full-product/clearances/P06.json)): the scenario passes with destinations Anthropic, Anthropic, OpenAI, both at S3 (`the_scenario_routes_three_prompts_and_transfers_history_once_confirmed`) and through the terminal's application path on the Ratatui backend (`the_scenario_routes_three_prompts_through_the_terminal`). The one-Provider differential ran b-model-arg, b-two-prompts and a-project-haiku. On both targets, these fall on the same rows:
      - /model's echo, result and pin rows;
      - the prompt echoes and the replies;
      - the completion rows.

      Ryuzi's second request carries user 'Reply with one line.', assistant 'Mock reply.' and user 'Second prompt.', in the comparator's order. The settings file after /model matches, apart from the key order in b-model-arg (narrowed, C09).
    - Entry 2 ([P06-consent-confirmation](../../full-product/clearances/P06-consent-confirmation.json)): no comparator counterpart, because the comparator has no Provider-to-Provider transfer.
      - These tests pass: `a_selection_from_none_waits_for_consent_and_going_back_leaves_no_model`, `a_switch_while_the_first_reply_streams_waits_for_its_end_and_then_asks_for_consent`, `a_consent_given_after_the_history_changed_selects_nothing`, and the scenario's cancel-then-confirm steps.
      - Nothing is sent while the panel is pending or after cancel. After accept, the selection is saved, and nothing is sent until the third prompt.
      - The rows that follow a fixture match it: rows 36, 37 and 39 of the picker fixture's confirmation, and 'Kept model as <id>' from env-model-120x40.
      - The live binary has one Provider, so it cannot reach the panel.
    - Entry 3 ([P06-selection-states](../../full-product/clearances/P06-selection-states.json)):
      - At S3, these pass with the domain and Session tests: `a_removed_credential_unsets_the_model_and_a_second_login_adopts_nothing` (access only, no Active Model, Confirm then cancel leaves it unset, no OpenAI request), `an_unavailable_model_is_unset_and_no_longer_resolves` and `a_login_while_the_first_reply_streams_adopts_no_default_model`.
      - Live, in x-no-model-prompt, Ryuzi echoes the prompt with 'No model selected · Run /model to choose one' under it and sends nothing. The comparator answers with its built-in default. This is a deliberate difference: Ryuzi has no built-in default (ADR 0010 part 2).
    - Entry 4 ([P06-cli-resolution](../../full-product/clearances/P06-cli-resolution.json)):
      - At S3, these pass with the domain's `resolve_configured` tests: `a_bare_id_in_both_catalogs_fails_and_a_qualified_one_sends_only_the_id` ('openai::org::model' splits once) and `a_headless_transfer_fails_before_dispatch_and_changes_nothing`. terminal_model passes 5 of 5.
      - In x-model-no-key and x-model-https-url, both targets open the shell with the model and 'API Usage Billing' on row 2, exit 0 after Ctrl+C twice, and send no request. Ryuzi shows the ID; the comparator shows its label 'Haiku 4.5' (ADR 0001).
      - In x-no-key-prompt, rows 6 and 7 ('❯ Reply with one line.', then '  ⎿ ', a no-break space and 'Not logged in · Please run /login') are identical, and nothing is sent.
      - New, x-model-unknown-provider (`--model nowhere::some-model`): the comparator opens its shell. Ryuzi writes 'error: Not logged in to provider: nowhere' and exits 1, 39 ms after the start (observed, not compared). The clearance states this as Ryuzi's own refusal under ADR 0001's '<provider-id>::<model-id>' form.
    - Entry 5 ([P06-dispatch-restriction](../../full-product/clearances/P06-dispatch-restriction.json)): checked at S3 with synthetic intents. `helpers_send_nothing_until_a_submitted_prompt_and_never_to_another_provider` passes:
      - Before the first prompt, compaction, suggestion, fallback and delegated intents are denied with `AwaitingPrompt`.
      - After the confirmed transfer, a same-Provider change does not release the wait.
      - After the prompt, a delegated helper aimed at the other Provider is denied with `OtherProvider`.
      - Each recording Provider holds 1 request.

      Live, in all 17 Ryuzi runs, no request preceded a submitted prompt (ADR 0007). The comparator sends a validation request and title requests, a deliberate difference.
    - Entry 6 ([P06-chunk-stream](../../full-product/clearances/P06-chunk-stream.json)):
      - These tests pass on the Ratatui backend: `a_reply_streams_into_the_spinner_and_is_drawn_once_its_block_ends`, `the_spinner_shows_the_elapsed_seconds_after_16_seconds_without_reply_text`, `a_turn_of_a_minute_or_more_shows_minutes_and_rounded_seconds`, `the_spinner_plays_its_frames_forward_then_back` and `an_empty_text_block_draws_no_reply_row`.
      - In b-stream-one-line, b-stream-two-lines and x-stream-minute, both targets show the same order:
        - no reply text before `content_block_stop`;
        - '↓ 2 tokens' after the first part, and '↓ 3 tokens' after the second;
        - at the block's end, the reply two rows below the echo;
        - at `message_stop`, a blank spinner row, and the completion row two rows below the reply.
      - The step times differ between the targets, so the timer cells are compared by their rule. Observed values in `cf36ea9b`: neither target showed a suffix while no text part had arrived, up to 15.1 s on the comparator and 14.8 s on Ryuzi. The bare timer first showed 19 s on the comparator and 18 s on Ryuzi.
      - The minute form is the same. The comparator showed '(1m 1s · ↓ 3 tokens)' and 'for 1m 38s'. Ryuzi showed '(1m 1s · ↓ 3 tokens)', '(2m 0s · ↓ 3 tokens)' and 'Worked for 2m 9s'.
      - By static reading, the bundle's spinner formats the duration with no trailing-zero elision.
    - Entry 7 ([P06-model-origin-display](../../full-product/clearances/P06-model-origin-display.json)):
      - On the pseudo console, `the_project_file_names_the_model_under_the_header_and_in_the_detailed_transcript` and `the_local_file_user_file_option_and_variable_show_no_origin` pass.
      - In b-origin-project and x-origin-project-no-key, row 2 ('<id> · API Usage Billing') and row 5 ('▎ Using claude-haiku-4-5 (from .ryuzi\settings.json) · /model') are identical after the ADR 0001 substitutions, in the composer and in the Ctrl+O view.
      - b-origin-env, b-origin-flag and b-origin-user show no notice on either target.
      - In a-project-haiku, the notice goes after /model on both.
    - Entry 8 ([P06-offline-tests](../../full-product/clearances/P06-offline-tests.json)): the checks above, run with every ANTHROPIC_*, CLAUDE*, OPENAI_*, AWS_*, GOOGLE_*, RYUZI_* and proxy variable removed. The clearance names P04's branch at `3c7360c` as the M1 shell.
    - Deliberate differences:
      - the model shown as its ID (ADR 0001);
      - `--model nowhere::some-model` refused, under ADR 0001's provider-qualified form;
      - a prompt with no Model selected sends nothing (ADR 0010 part 2);
      - no validation or title request (ADR 0007).
    - Narrowed, each in its clearance, and not deciding the verdict:
      - row 35's 'Not logged in · run /login', and /model with no key (C04);
      - the placeholder 'Once fixed, resend your message' after a refused prompt (P08, C04);
      - the mode footer, the effort row and the detailed view's other footer keys;
      - the comparator's auto-mode notice and its hidden-notice row. In b-origin-project-opus, the comparator shows the auto-mode notice on rows 5 to 8, '1 more notice hidden' on row 9, and the origin notice on row 10 under Ctrl+O;
      - the resume hint after exit (M3);
      - the tip row, and the stall row, observed 78.8 s after Enter in `cf36ea9b` and 81.2 s in `b3e62910` (C05, P08, P10);
      - the key order of a rewritten settings file (C09);
      - the comparator's private profile files.
    - Hygiene:
      - The comparator's SHA-256 was `22c67de30d21ccd540329b9c81d045f023338be79ebfbce700be8656bae44a9a` before the first probe, at each probe start, and after the last.
      - No request reached the proxy, and no non-loopback endpoint was opened.
      - The Credential Manager count stayed at 41 before and after every run, and no process was left.
      - The export replaced the host name 90 times, as recorded in the evidence's REDACTIONS.md. A second scan, ignoring letter case, found no account name, host name, home path or real-profile term. The scan list was deleted.
      - No repository file was edited.
  - Reviews: Standards approved with six minor findings and Spec with four; none blocks. Neither ran a comparator probe, so neither has an evidence ID of its own. Both checked `bda50d0`, and Standards also checked `feb3d73` and the earlier test-only commits. Each finding is corrected here, listed under Unverified, or left under Notes for the owner.
  - Corrected here:
    - Queued for characterize (Spec). The fix round queued only the rows it narrowed, but the clearances also rely on comparator runs that no fixture records. Queued for C04:
      - the no-key launch opening the shell with the model and 'API Usage Billing' on row 2, then exit 0 after Ctrl+C twice, with no request (evidence `9ee8894d-0f40-4e93-ae0e-7eb65adb07fa`, x-model-no-key and x-model-https-url; again in `cf36ea9b`);
      - the origin notice with no key (`9ee8894d`, x-origin-project-no-key; again in `cf36ea9b`);
      - the refusal rows 6 and 7, 'Not logged in · Please run /login', with no request (`b3e62910-7893-4e11-94e4-2ef709f620f0`, x-no-key-prompt; again in `cf36ea9b`).
    - The test-first record (Spec, Standards). `the_shell_has_the_provider_without_a_key_and_print_mode_needs_one_and_an_http_url` (`src/adapters/output/anthropic.rs`) was written with the fix in `e413f0f`, so it never had a red run. It is why the unit count rose from 218 to 219. The two new pseudo-console tests cover its behaviour at red (above).
  - Unverified, in addition to the lists in the comments above:
    - hours and days in the duration format: static reading and unit tests only, since no comparator run passed an hour;
    - /model with no key on the comparator (C04), and the stall row's timing and retry countdown (C05);
    - the two-Provider paths through the live binary, which has one Provider: the consent panel, the transfer, and the selection cases under Notes. They are checked at S3 and on the Ratatui backend only;
    - a delegated intent after the transfer, at the Chat (Parity). After the confirmed transfer, the S3 test re-checks compaction, suggestion and fallback, but not delegated. At the Session, `accepting_sets_the_model_and_only_a_submitted_prompt_releases_the_wait` denies all six intents after a confirmed transfer, delegated among them. `Session::dispatch` does not read the intent, so one synthetic compaction intent stands for both manual and automatic compaction.
  - Notes for the owner:
    - For Decide:
      - Checks 6 and 7 and ADR 0018's row 9 (above, and the review-round comment).
      - The login rule for a launch-configured Model without access (Standards, Spec):
        - `P06-selection-states.json` repeats the design's table: a login without a usable Active Model in an empty Session adopts the new Provider's Default Model.
        - The code and `P06-cli-resolution.json` keep a launch-configured Model whose Provider has no access, even on a login to another Provider with a Default Model. `Session::login` does this, and `a_configured_model_without_access_is_selected_and_sends_nothing_until_a_login` asserts `Login::Kept` for `login("openai")`.
        - The readings are (a) a configured Model counts as usable for this rule, because an explicit configuration beats a Default Model (the code and `session.rs`'s module doc), or (b) only a Model with access counts (the clearance's wording), so the login adopts the new Provider's Default Model.
        - Record the choice in `P06-selection-states.json` or the plan.
      - Two resolution points (Spec), neither reachable with the live binary's single Provider:
        - `Chat::resolve_configured` resolves a bare launch ID among Providers without access when no Provider with access offers it. That goes beyond the design's rule of exactly one available (Provider, Model) pair.
        - `P06-cli-resolution.json` says interactive and print callers share the rules, but print mode resolves among Providers with access only.
    - Record corrections, not made here because this step records only the delivery in this ticket:
      - `P06-cli-resolution.json` does not say that an unset `ANTHROPIC_BASE_URL` defaults to `https://api.anthropic.com`. So a key with no base URL now gives access, and a prompt then fails before sending. The adapter test covers this (Spec).
      - Stale provenance (Standards, Spec): three doc comments still call 'Not logged in · Please run /login' a static reading, not compared. `b3e62910` (x-no-key-prompt) compared it, and `cf36ea9b` compared it again; the comments should cite that evidence. They are on:
        - `refusal()` in `src/adapters/input/tui/conversation.rs`;
        - `a_prompt_to_a_configured_model_without_provider_access_sends_nothing` in `tests/terminal_model.rs`;
        - `a_configured_model_without_access_is_shown_and_a_prompt_to_it_sends_nothing` in `src/adapters/input/tui/tests.rs`.
      - The C04, C05 and C09 queue items in this ticket's comments exist only here; tickets 04, 05 and 09 carry nothing for P06. The Integrate phase should carry them over, as noted for P04.
    - Code (Standards, minor):
      - Print mode bypasses the dispatch check. `src/main.rs` resolves the Model through `Chat::choose_headless` but sends with `Anthropic::reply` directly, bypassing `Chat::submit`, `Session::submit` and the check. Yet `application/chat.rs` says the shell, print mode and tests drive the same use cases. Behaviour is the same today, because a print run's Session is always empty. Either route print mode's request through `Chat::submit` and `Outgoing`, or narrow that sentence. `choose_headless` also drops its `Refused` reason (`.ok()` becomes `Unconfigured::Unsupported`), which is consistent with `selection::refused` staying unused until M3.
      - `launched()` in `src/adapters/input/tui.rs` selects the configured Model as a side effect inside an `Option::filter` predicate. A `match` or `if let` on `chat.configure` would make that visible (style).
      - Some items are kept for S3 under `#[cfg_attr(not(test), expect(dead_code, reason = ...))]`: `Intent`'s helper variants, `Session::remove_model`, `Chat::helper`, `Chat::forget_model` and `selection::refused`. `Session::dispatch`'s `_intent` is never read. The helper tickets and M3's resume should wire them up or remove them.
    - Ports: the Standards review's refusing logger could not bind the node's assigned loopback port. The Parity check's guard (probe label parity-p06) had been listening on it since 03:57:25 (+07:00). Standards' runs still pointed at that port, which refused. Read without being changed, the guard's log shows only connections from the guard's own process, none from Standards' runs. Two nodes were given the same port, and the orchestrator should check why.
    - Integration: this branch carries P04's commits. So the untracked, empty `src/adapters/input/tui/menu.rs` in the main checkout, which [ticket 19](../../full-product/issues/19-discover-and-dismiss-a-command-or-mention.md) notes, still blocks the merge. Spec saw it there and left it.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-08, integration under owner delegation: `w7/tip` (`be34837`), which carries `p06/w7-p06-offline-routing-and-consent` (`8a1287d`) and the [wave 7 report](../../full-product/waves/w7.md), was merged into `main` with `--no-ff` as `219958a52c8e7c2fbb5ae152d305de3462b49396`, without conflict; its tree equals `w7/tip`'s. On that commit the root crate passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, and `cargo test --locked --no-fail-fast -- --ignored --test-threads=1` passes all 63 ignored tests, the pseudo-console lanes and the live S6 print lane; the three tools pass fmt, Clippy with `-D warnings` and their tests; and all 277 fixtures and 99 clearances parse. The [wave 7 report](../../full-product/waves/w7.md#integration-and-gates) records the counts.
  - Integrated, delivered and verified: the eight cleared entries, as the Integrated line names them. Evidence: the parity check `cf36ea9b-91af-4e49-8525-f345a1740034` at `bda50d0` (all eight matched). An earlier independent differential, `caf2034c-2e8b-44d4-a66b-9ec2d8b565a5`, checked `7d77bab`, before the review and fix rounds; no commit cited it before this one (wave 7 report, outcome table and finding 2).
  - The merged tree is not compared yet: the consolidation's `e94af5c` joined this ticket's model label in the header with P03's header (wave 7 report, finding 5).
  - Accepted with the integration and left for P06's next cycle (wave 7 report, finding 11): acceptance checks 6 and 7 are to be reworded to follow the cleared entries, as the comment above leaves to Decide; the stale doc comments the reviews named; and print mode bypasses `Chat::submit`.
  - M2: this ticket's integration is one item of M2's exit evidence. M2 stays Pending until M1 is Complete, and also needs the protected-store checks and the separate authorized live proof ([ADR 0017](../../../docs/adr/0017-live-proof-against-a-local-ollama-server.md)).
  - Open decision in the delivery map, before P06's next cycle: D33 (keep a launch-configured Model after `/login` or adopt the Provider's Default Model, a bare ID among Providers without access, and print against interactive resolution).
  - Still unverified: the items in the Unverified lists above.
- 2026-12-08, owner rulings under delegation: [ADR 0036](../../../docs/adr/0036-one-model-resolver-for-print-and-interactive-modes.md) settles D33 for P06's next cycle.
  - One resolver serves print and interactive modes, so print mode resolves as the shell does.
  - A bare ID resolves to the active Provider if it serves the ID, else to the single connected Provider that serves it. If several connected Providers serve it, the error asks for the `provider::id` form. If only Providers without access list it, the error names them and says how to connect. At launch no Provider is active, so a bare ID that two connected Providers serve stays ambiguous.
  - The login rule follows reading (b), as ADR 0036 words it. After `/login`, a launch-configured Model without access stays if the newly active Provider serves it. Otherwise, in an empty Session, Ryuzi switches to that Provider's Default Model, from its listing or Provider settings, with one notice naming both Models. `a_configured_model_without_access_is_selected_and_sends_nothing_until_a_login`'s `Login::Kept` for `login("openai")` changes with it.
  - The design's selection table and CLI resolution paragraph, the [multi-provider spec](../spec.md) and ADR 0001 state it.
  - Checks 6 and 7 are unchanged by this ruling and stay to be reworded.
- 2026-12-09, workflow under owner delegation: the seven wave 9 entries on `p06/w9-p06-single-resolver-print-submit`. The branch starts at P08's `p08/w9-p08-merge-main-and-verify` at `e92eb2485eff8d05d4f3c7b777c621cf6e6df8aa`, whose delivery passed its checks there and whose integration is pending. `main` (`c6633a9`) and this ticket's wave 7 branch (`8a1287d`) were already its ancestors, so no merge was made. This is not integration.
  - Commits:
    - `85a21723c13297edc8b0f67ab6dd948fe8a2c72f`: the seven clearances, and the restated P06-cli-resolution.json and P06-selection-states.json;
    - `ab7b47c005c6735154a8e218fbc9ec963fc0a0fe`: failing tests. The resolver's new signature keeps the wave 7 rules among connected Providers, `Session::configure` is `todo!()`, the shell's launch error is dropped, and the wording for Providers without access is `todo!()`;
    - `424e491233b1088a0b2d726b7fb07a25dd2d5ed4`: the implementation;
    - `66e054896cbd0f3dc496817d4fded7c3b49b02d7`: finding 8's records;
    - `a7f711616b75063775f63a8a10db4c9ec4ea623f`: this comment's first version, checks 6 and 7, the C01 queue item, the restated P06-dispatch-restriction.json and the register's no-key row;
    - the commit that follows it: the stream cases' and the lane's results, which waited for the serial lock.
  - What changed:
    - One resolver, `SelectedModel::resolve(active, offers)`. `/model` reaches it through `Chat::resolve`; the shell's launch and print mode reach it through `Chat::choose_headless`, with no Provider active yet. `Chat::configure` and `Chat::resolve_configured` are gone.
    - A launch-configured Model that only Providers without access list is the Session's Model until a login (`Session::configure`).
    - A launch selection that names no Model opens the shell. A prompt is then refused with the resolver's words until a Model is selected.
    - The login rule is `Session::login(provider, models, default)`, with `Login::Replaced`.
    - Print mode goes through `Chat::submit`, `Outgoing::reply` and `Chat::finish` or `Chat::fail`. `Provider::stream` reports the stream's events and returns the reply, and the events moved to `domain::turn`. `choose_headless`'s `Refused` reason is reported.
    - `Intent` and `Session::dispatch`'s unread `_intent` are removed; `Chat::helper` takes the recipient alone.
    - `launched()` uses a `match`.
    - The refusal's wording moved to `selection::denied`, with its doc comment citing `b3e62910` and `cf36ea9b`, as do the two test comments.
  - Test first: at `ab7b47c`, run with `cargo test --locked --no-fail-fast` (logs/test-first-ab7b47c.log in evidence `e7879162-819e-4801-ace6-489df85bf935`):
    - 12 of 329 unit tests failed, each for its own reason:
      - the two selection wording tests reached the `todo!()`;
      - the domain resolver tests got the wave 7 results (`Unknown` and `Ambiguous` where the active Provider or `NotConnected` was due);
      - the Session's login test reached the `todo!()` in `configure`;
      - the three Chat tests got `Unknown` or the wave 7 ambiguity;
      - the four Ratatui tests got row 2 without the configured Model, 'No model selected · Run /model to choose one' in place of the launch error, or the wave 7 ambiguity wording.
    - 2 of 28 print tests failed, both with `ryuzi: unsupported invocation` on stderr.
    - The pseudo-console terminal_model lane at `ab7b47c` (logs/test-first-ab7b47c-terminal_model.log) failed 4 of 6, each for the expected reason: row 2 without the configured Model (two tests), the refusal 'No model selected · Run /model to choose one' for `--model nowhere::some-model`, and the login test's prompt unanswered at step 12. The origin tests passed.
  - Checks at `66e0548` (code `424e491`), every provider and session variable removed, RYUZI_TEST_ROOT, TEMP and TMP under the probe root, the harness's proxy at a refusing guard on the node's assigned port:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass (logs/fmt-clippy-66e0548.log).
    - `cargo test --locked` and `cargo test --offline --locked`: 329 unit, 4 cli_auth, 23 cli_root, 1 cli_version, 28 print (1 ignored), 21 stream_json (2 ignored), 2 terminal_discovery and 1 terminal_shell tests pass (logs/test-offline-66e0548.log).
    - The pseudo-console lane (`-- --ignored --test-threads=1`): terminal_model 6 and terminal_access 7 pass at `424e491`, outside the serial lock, since neither compares millisecond bounds (logs/lane-424e491-terminal_model-access.log). Under the serial lock at `a7f7116` (code `424e491`; evidence `baaeb9b4-4128-40f9-a984-0c5c2a81c740`, logs/lane-a7f7116-*.log), all 77 pass: terminal_shell 11, terminal_model 6, terminal_access 7, terminal_composer 8, terminal_default_renderer 13, terminal_discovery 15, terminal_exit 6 and terminal_help 11.
  - Differential, evidence `e7879162-819e-4801-ace6-489df85bf935`, with Ryuzi's release build of `66e0548`, whose `--version --verbose` names that commit.
    - Hygiene: the comparator's SHA-256 was `22c67de30d21ccd540329b9c81d045f023338be79ebfbce700be8656bae44a9a` before the first probe and after the last (logs/hygiene.log).
    - Conditions: every run had fresh workspace, home, profile, app data, TEMP and TMP under the probe root, and an environment built from scratch. PATH held system folders only, with no git. The git egress guard was set, with `GIT_SSH_COMMAND` at a stub; the stub never ran. HTTPS_PROXY and HTTP_PROXY pointed at a refusing guard on the node's assigned port, with NO_PROXY=127.0.0.1,localhost, a dummy key or none, and a loopback mock provider.
    - Print mode, piped (scripts/batch.py, groups R, P and S; scripts/pairs.py and compare.py):
      - Entry 1, ADR 0036 in print mode:
        - With `ANTHROPIC_API_KEY` unset (two runs), empty, or unset together with `ANTHROPIC_BASE_URL`, both targets wrote the same bytes: 'Not logged in · Please run /login' and LF on stdout, empty stderr, exit 1, no request. Their temporary directories held `ryuzi/` against `claude/` with its transient probe.
        - The same in JSON and stream-json output: the comparator wrote a JSON result (`api_error` `no_credential`) and, in stream-json, `system/init`, a synthetic assistant record and that result. Ryuzi writes 'Error: Not logged in · Please run /login' on stderr. Both exit 1. Narrowed out (synthetic error records are P10's, ADR 0040) and queued for C01.
        - `--model openai::gpt-5` and `--model ::claude-sonnet-4-6`: the comparator sent the whole ID and printed the reply, exit 0. Ryuzi wrote 'Error: Not logged in to provider: openai' or 'Error: A model is named as <provider>::<model> or <model>', exit 1, with nothing written. This is deliberate under ADR 0036 and ADR 0001, and queued for C01 as measurements.
      - Entry 3, print mode through submit, all matched: P05's stdin-text, json-result, the four prompt-argument and text-format lists, the seven argument-list cases of input-and-value-errors and three model-precedence cases, and P08's stream-json records (one prompt, stream-json input with two records, and ADR 0039's follow-up in text, JSON and stream-json).
        - Text output is byte for byte the same.
        - JSON and stream-json records have no difference beyond the normalizations and decided values.
        - Every request carries the same user and assistant messages; the second stream-json input request carries the first exchange.
    - Interactive at 120x40 (idriver/, retargeted from cf36ea9b's driver, one run per target and case; regress.py sets this run's differing row pairs against cf36ea9b's):
      - Entry 7, regression of the eight integrated entries: b-origin-project, b-origin-env, b-origin-flag, b-origin-user, x-origin-project-no-key, a-project-haiku, b-model-arg, b-two-prompts, x-model-no-key and x-no-key-prompt gave the same differing row pairs as cf36ea9b's runs. The only exceptions are the comparator's random tokens: the session ID in its resume hint, and its random completion verb against Ryuzi's 'Worked'. So header row 2, the origin notice on row 5 and the Ctrl+O view, the /model rows, the prompt, reply and completion rows, and the no-key rows 6 and 7 are unchanged. The stream cases ran under the serial lock (evidence `baaeb9b4-4128-40f9-a984-0c5c2a81c740`, held 20:51:41 to 21:29:39 +07:00). There, b-stream-one-line and b-stream-two-lines gave cf36ea9b's pairs apart from the comparator's random verbs and session IDs and timer cells, which are compared by their rule. Both targets show the same order (logs/streamcheck-batch2.txt):
        - no reply text before `content_block_stop`;
        - '↓ 2 tokens' after the first part and '↓ 3 tokens' after the second;
        - at the block's end, the reply two rows below the echo (one row, or two for two lines);
        - at `message_stop`, a blank spinner row and the completion row two rows below the reply.

        Observed, not compared: before any text part, the comparator showed no timer up to 15,398 ms after Enter and '(16s)' at 16,265 ms (b-stream-two-lines). Ryuzi showed none up to 14,829 ms and '(18s)' at 18,824 ms.
      - Entry 1 in the shell, x-model-unknown-provider-prompt (`--model nowhere::some-model`, one prompt):
        - The comparator opens its shell with the ID and 'API Usage Billing' on row 2 and its not-recognized warning on row 5, and sends the prompt.
        - Ryuzi opens its shell with the logo alone on row 2. It echoes the prompt on row 6 and refuses it on row 7 with 'Not logged in to provider: nowhere', and sends nothing.
        - The shell opening is parity (also fixtures/selection/launch-model-unknown-qualified-alias-120x40.json); the refusal is deliberate (ADR 0036).
      - Entry 2, Ryuzi only, x-login-keeps-configured: `--model claude-haiku-4-5` with no key shows 'claude-haiku-4-5 · API Usage Billing' on row 2. `/login anthropic` with a pasted key gives 'Logged in to Anthropic' and the saved-key row, with row 2 unchanged. The prompt went to the mock with model `claude-haiku-4-5`. The comparator's /login opens its own method menu (P07, P12), so there is no counterpart.
    - Hygiene:
      - The Credential Manager had 41 target names before and after every batch, none new and none removed.
      - The guard logged no connection from a probe, only the driver's own liveness checks.
      - No process was left, and no non-loopback endpoint was opened.
  - Acceptance checks 6 and 7 are reworded to the cleared entries and checked. Their entries' tests pass at `424e491`: the Ratatui stream tests, and the Ratatui and pseudo-console origin tests. This cycle's regression matched the stream rows (`baaeb9b4`) and the origin rows (`e7879162`).
  - Queued for characterize: C01, the print-mode observations above (ticket 01, Measurement, last item).
  - Unverified:
    - Through the live binary, which has one Provider: the two-Provider paths, which are checked at S3 and on the Ratatui backend only. They are the consent panel, the login rule's switch and access-only branches, and the refusal naming several Providers.
    - The JSON and stream-json display of a refused prompt.
  - For Decide:
    - ADR 0018's sentence 'When the project file supplies the model, row 9 reads `1 more notice hidden (ctrl+o to expand)` …' describes the fixture's Opus 4.6 case, where the comparator's auto-mode notice comes first. With the origin notice alone it is on row 5 (evidence `9073b279`).
    - ADR 0031 and ADR 0019 citing `09c4fbb8` (the rest of finding 8).
    - The reading of ADR 0036's 'Where the errors appear' this cycle applies: every launch selection that names no Model opens the shell, not only the measured single-Provider case (P06-single-resolver.json). The wave 7 rule ended the launch for a `--model` error.
    - Check 5 names compaction, suggestion, fallback and delegated intents. Since finding 11's removal of `Intent`, its tests check one synthetic helper request, as every helper is checked alike.
  - The serial lock: other nodes held it from 17:49 to 20:51 (+07:00), so the stream cases and the lane ran after this comment's first version (`a7f7116`). This comment was updated with their results; scripts/serial.ps1 took the lock, ran both, and released it.
  - Redaction: evidence `e7879162`'s export scanned all 81 runs, ignoring letter case, for the account name, the host name, the home path and a list of real-profile terms. No run held real-profile content. 59 replacements of the host name, account name or home path were made in boot records, session files, environment records and logs, as REDACTIONS.md records. A second scan of the exported directory found none of these values. The scan list was kept outside the evidence directory and deleted after the scan. Evidence `baaeb9b4`'s export did the same for its 4 runs and logs: no real-profile content, 14 replacements, and none of the values found by the second scan. Its scan list was made again and deleted after the scan.
  - Integrated: pending until the owner integrates the branch.
- 2026-12-10, fix round after the independent parity check, workflow under owner delegation. No code, test, fixture or clearance changed. This comment is the only change.
  - The parity check, evidence `be9e9516-6ab2-484b-a091-deee3f01066b`, checked `5d793d1` (code `424e491`). It matched all ten P06 clearances but gave the verdict incomplete, for regression cases it did not compare:
    - the cases whose fixtures compare millisecond bounds, which need the serial lock; other nodes held the lock from 22:03 to 01:17 (+07:00);
    - six on-every-attempt retry variants and four batching variants with timed stdin writes, which its driver did not run.
  - This round compared those cases, evidence `e185b149-391d-422b-b295-eb9d4b97d9a7`, checking the same commit `5d793d1` (Ryuzi's release build; `--version --verbose` names that commit). It used the retargeted drivers of `be9e9516`, themselves `1fc68baf`'s, and set each result beside the baseline those drivers use. Nothing differed from a baseline.
    - Under the serial lock, session 1 from 02:00:27 to 03:20:58 and session 2 from 03:53:37 to 03:53:59 (+07:00):
      - P08's 10 interactive cases (md120, long120, md80, long80, three120, think120, err400, stream80, noblock120, noblock3x120; P08-e1-80x24, P08-e3-120x40 and the interactive no-content follow-up) match step by step: 0 row, style, visible-cursor, mode and final-state differences. They have the same steps and set-apart rows as `1fc68baf`, equal file effects and history, and both targets exit 0.
      - P03's 15 timed cases: 0 differing items, the same as `108484ee`.
      - The 30 serial P03 cases of `7529eb10`'s p3b driver: the same steps and differing lines as `7529eb10`. Session 1 could not start conctrld and conkill, because their console-mode wrapper, tests/terminal_exit.rs built from HEAD, was not in the driver's build folder. Session 2 ran both.
      - P04's dismiss120, long80 and long120: the same as `7529eb10`.
      - P07's key-ctrl-c: the same as `ef56fdbc`. Both targets exit by themselves with code 1, with gaps of 790 and 786 ms between the Ctrl+C writes, and the compared screens are equal.
      - terminal_live (P08-live-interactive) passes, and so does the pseudo-console lane: all 77 (terminal_shell 11, terminal_model 6, terminal_access 7, terminal_composer 8, terminal_default_renderer 13, terminal_discovery 15, terminal_exit 6, terminal_help 11).
    - Print, three targets (comparator, HEAD, base `e92eb24`), no lock needed:
      - The six on-every-attempt variants of print/connection-reset-after-response-start.json:
        - HEAD equals base in each: masked stdout and stderr, exit status, request bodies and file listings.
        - The comparator agrees with the fixture: exit 1, 12 requests, and in text mode the same bytes.
        - Ryuzi sends one request, as ADR 0009 and P08-dropped-stream.json set it.
      - The four timed-write variants of print/stream-json-input-batching.json, with the schedules of that fixture's driver (evidence `d44326a3`):
        - In this round's driver, a wait not met within 15 s is recorded and the schedule goes on. The comparator met every wait within 0.6 s.
        - HEAD equals base in each.
        - Ryuzi reads stdin to its end before its first Turn, which P08-stream-json-input.json leaves unclaimed and C05 holds as queued.
      - In every print case, the comparator's differences from HEAD equal its differences from base.
    - Not re-run by this round: P01's stderr-closed variants whose reader closes after a first read. P01's own S1 harness covers them; in `be9e9516` it ran at this HEAD, and every Ryuzi check passed.
    - Tests at `5d793d1`, with RYUZI_TEST_ROOT, TEMP and TMP under the probe root and provider and session variables removed:
      - `cargo fmt --check` and `cargo clippy --all-targets --locked --offline -- -D warnings` are clean.
      - `cargo test --locked --offline` passes: 329 unit, 4 cli_auth, 23 cli_root, 1 cli_version, 28 print (1 ignored), 21 stream_json (2 ignored), 2 terminal_discovery and 1 terminal_shell.
      - The live Ollama lane passes: print 1 and stream_json 2.
    - Hygiene:
      - The comparator's SHA-256 matched the pin before the first probe and after the last (03:54:50).
      - Credential Manager had 41 target names throughout.
      - The git stub never ran, and no process was left.
      - The refusing logger on the node's assigned port recorded 50 lines: 43 `CONNECT downloads.claude.ai:443` and 7 `POST /v1/messages`. All fall strictly inside comparator runs' time windows, and none inside any of Ryuzi's 69. This attribution rests on timing, because the logger has no process IDs. Each CONNECT comes 0.57-0.67 s after a comparator launch. The POSTs come from comparator runs whose cleared drivers point its base URL at the proxy, the same pattern `1fc68baf` and `be9e9516` recorded.
    - Redaction:
      - The export replaced the host name in 83 places and dummy keys in 519, and withheld 18 comparator session key files.
      - The account name and home path were not found, and no real-profile content was found.
      - A second scan found none of these values.
      - The scan list was kept outside the evidence directory and deleted after the scan.
  - Still unverified, unchanged from the comment above: the two-Provider paths through the live binary, and the JSON and stream-json display of a refused prompt (queued for C01).
  - Integrated: pending until the owner integrates the branch.
