# P05: Read and emit a single print result

ID: P05

Status: ready-for-agent

Milestone: M1

Families: F01

Seams: S1, S3

Requires gates: D0

Predecessors: P01

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P01: Query the native CLI](16-query-the-native-cli.md); accepted M0 contracts for this entry.

## Delivery

- [ ] Exercise the production entry/codec with a controlled result and EOF; text and single-result JSON use the measured channels, malformed input adds no decoration or TUI. No test-only CLI. The result comes from the Anthropic Messages adapter, configured from `ANTHROPIC_API_KEY` and `ANTHROPIC_BASE_URL` and run against `tools/mock-provider` at S3 ([ADR 0008](../../../docs/adr/0008-print-source-uses-the-anthropic-adapter.md)).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P01](16-query-the-native-cli.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
