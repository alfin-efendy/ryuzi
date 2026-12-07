# P08: Stream an Anthropic reply

ID: P08

Status: ready-for-agent

Milestone: M2

Families: F04, F05

Seams: S2, S3, S6

Requires gates: D0, M1

Predecessors: P06

Clearance: recorded ([P08.json](../clearances/P08.json), [P08-stream-json-input.json](../clearances/P08-stream-json-input.json), [P08-dropped-stream.json](../clearances/P08-dropped-stream.json), [P08-live-ollama.json](../clearances/P08-live-ollama.json))

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P06: Prove provider routing and consent offline](../../multi-provider-chat/issues/01-offline-provider-routing.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). For the four recorded entries (stream-json output, stream-json input, a stream cut after its response started, and the live S6 run in print mode), P06 is verified on its branch with its integration pending, and their contracts are C05's characterized print fixtures named in each record. Still blocked by their own clearance: the cancel of a second request (P10's interrupt), and the interactive entries (80x24, markdown, replies taller than the screen, three prompts, the thinking display and the failure display), whose C05 fixtures are characterized but not cleared by this run.

## Delivery

- [ ] Against a controlled protocol endpoint, inspect exact Model ID and ordered payload, release chunks separately, then cancel a second request. No secret in the public output.
- [ ] Live at S6 ([ADR 0017](../../../docs/adr/0017-live-proof-against-a-local-ollama-server.md), amending [ADR 0014](../../../docs/adr/0014-providers-and-subscription-login.md)): stream a reply from the local Ollama server through `/v1/messages`. A Claude subscription is checked only by the orchestrator at the end, until login succeeds and one prompt gets a reply; that check belongs to [P12](26-connect-using-an-eligible-account-method.md).
- [x] The stream-json formats in print mode, moved here from P05 by [ADR 0028](../../../docs/adr/0028-close-m1-with-p01-cycle-6-and-p05-cycle-3.md). They are `--output-format stream-json` with the `--verbose` it requires and `--input-format stream-json`, compared with C05's stream-json fixtures, such as [two text deltas](../../../fixtures/print/stream-json-two-deltas.json), and C01's argument rules. Until this entry delivers them, they stay refused as [P05-uncleared-boundaries.json](../clearances/P05-uncleared-boundaries.json) pins. The replay, partial-message and schema options stay with [P18](32-read-and-write-ordered-stream-records.md).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md), [C04](04-characterize-provider-access-and-selection.md), [C05](05-characterize-turn-streaming-and-interruption.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P06](../../multi-provider-chat/issues/01-offline-provider-routing.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-08, workflow under owner delegation: verified delivery of the four recorded entries (P08.json: stream-json output with `--verbose`, its record order under held events and a thinking block; P08-stream-json-input.json: user records; P08-dropped-stream.json: a stream cut after its response started; P08-live-ollama.json: the live S6 run in print mode) on `p08/w7-p08-stream-anthropic-reply` at `97c9d16`. Only the stream-json box is checked: the first box's cancel of a second request is P10's interrupt, and the live box's interactive part is a later entry.
  - Commits: `888ede8` (clearances, and P05-uncleared-boundaries.json handing over the two stream-json lists), `d7f70d6` and `ccbe312` (failing tests), `16b3c21` (implementation), `332eab9` (failing test from the differential) and `97c9d16` (fix). The branch starts at P06's `8a1287d` with C05's wave 7 fixtures merged (`9886512`); main at `b04ea3c` is its ancestor.
  - Test first: at `d7f70d6` the seven mock-backed tests in `tests/stream_json.rs` failed for the expected reasons (`ryuzi: unsupported invocation`; no system/init; the cut stream's failure on stderr). At `332eab9` the thinking test failed on the assistant record's usage keys. All pass at `97c9d16`.
  - Checks at `97c9d16`: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass (223 unit tests; 23 + 1 + 25 + 7 + 1 integration tests, the pseudo-console and live lanes ignored), with RYUZI_TEST_ROOT, TEMP and TMP under the probe root. The live lane, `cargo test --locked --test stream_json -- --ignored`, passes against the local Ollama server at `97c9d16`. No tool under `tools/` changed.
  - Differential (evidence `d07cb28f-a215-45ba-b0e4-fcae2c2c1cd7`, comparator sha256 checked before and after; Ryuzi at `16b3c21` for runs before the fix and at the fix for the rest): the held-event case, two runs per target, writes the same record kinds after the same events; the thinking case found the usage-object difference (runs 1 and 2), fixed and matched in runs 3 and 4; two user records, a malformed line alone and after a record, and empty input match. Every remaining difference is a decided value (ADR 0001, ADR 0020, P08.json). A reset after the first text delta on every attempt is ADR 0009's known difference: the comparator made 12 requests in 193.5 s (text) and 199.4 s (stream-json, ten system/api_retry records), Ryuzi one request in about 1 s, with the same terminal text and, without the retry records, the same stream-json records except usage (observed values, not compared). The live runs (Ryuzi only) wrote init, one text assistant record per Turn with an empty request_id and results with result_index 0 and 1.
  - Unverified: the after-status-line cut's retry (ADR 0009's parity part, with the retry entries), reset:1 and drop:N against the comparator (covered at S3 only), thinking with several deltas, records written one at a time on stdin, the profile's entries, and every narrowed-out interactive entry.
