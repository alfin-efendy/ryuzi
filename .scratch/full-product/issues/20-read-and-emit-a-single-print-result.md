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

Blocked by: none for the recorded entries: [`-p` with the prompt on stdin](../clearances/P05.json), [`-p "<prompt>" --output-format json`](../clearances/P05-json-result.json), [`-p` with no input](../clearances/P05-no-input.json), [`-p` with whitespace-only input](../clearances/P05-whitespace-only-input.json), [`-p --output-format nope` and `-p --input-format nope`](../clearances/P05-invalid-formats.json) and the [live smoke against the local Ollama server](../clearances/P05-live-ollama-smoke.json) (S6). Each runs with the model configured from `ANTHROPIC_MODEL`; the model Ryuzi uses when none is configured has no decision and stays a non-successful boundary. Every other print invocation ([P01: Query the native CLI](16-query-the-native-cli.md) for the CLI entries) requires its own scoped cycle and accepted M0 contract.

## Delivery

- [ ] Exercise the production entry/codec with a controlled result and EOF; text and single-result JSON use the measured channels, malformed input adds no decoration or TUI. No test-only CLI. The result comes from the Anthropic Messages adapter, configured from `ANTHROPIC_API_KEY` and `ANTHROPIC_BASE_URL` and run against `tools/mock-provider` at S3 ([ADR 0008](../../../docs/adr/0008-print-source-uses-the-anthropic-adapter.md)).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P01](16-query-the-native-cli.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
