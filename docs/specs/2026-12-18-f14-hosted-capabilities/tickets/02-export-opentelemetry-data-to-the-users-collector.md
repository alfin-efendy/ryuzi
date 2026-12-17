---
id: f14-hosted-capabilities/02
type: story
title: "Export OpenTelemetry data to the user's own collector"
status: ready-for-agent
blocked_by: []
covers: [R32]
areas: [telemetry/otel-export]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Export OpenTelemetry data to the user's own collector

## Outcome

With telemetry turned on, Ryuzi sends metrics, logs and traces to the user's own collector, with the exporters, endpoints, protocols, headers (and the headers helper), intervals, limits and content switches that the `OTEL_*` variables and `otelHeadersHelper` set, and with telemetry off it opens no connection. Demo path: run a print turn with the telemetry variables set against a local collector and see the data it received.

## Why

R32 is `unmeasured`: nothing records what the reference exports, and Ryuzi exports nothing. Spec: f14-hosted-capabilities R32.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run against a local collector that records what it receives, with `CLAUDE_CODE_ENABLE_TELEMETRY=1`, `OTEL_METRICS_EXPORTER=otlp` and `OTEL_EXPORTER_OTLP_ENDPOINT` set to the collector, when a print run ends, then the metrics, logs and traces it sent are recorded as a fixture, with the names and attributes that identify the product marked. Verify: the fixture and the measuring notes exist, and the ledger row of R32 changes to `measured` with the fixture as proof.
- [ ] AC2 Given the same run with Ryuzi, when a print run ends, then the collector has received the metrics the reference sends in the same run, with Ryuzi's own names where the reference names its product. Verify: a test at the executable seam compares the collector's record with the fixture.
- [ ] AC3 Given the exporters, protocols, headers, `otelHeadersHelper`, intervals, limits and content switches that the recording covers, when each is set, then Ryuzi's export follows it as the reference does. Verify: a test per recorded variable group at the executable seam.
- [ ] AC4 Given telemetry off, when a print run ends, then Ryuzi opens no connection to a collector and sends no OpenTelemetry data. Verify: a test at the executable seam with a collector that fails on any connection.
- [ ] AC5 The ledger row of R32 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, environment, pipes and a fresh profile, observed through what a local collector receives, against the mock Provider.

## Edge cases to pin

- The git probe removes the `OTEL_*` and `ANT_OTEL_*` variables before git starts; the export must not change that.
- A headers helper that fails or prints nothing.
- An endpoint that refuses the connection: the print run still ends with its own status.

## Scope

Owns: telemetry/otel-export.
Touches shared: the print run's end-of-run hook, the environment reader.
Out of scope: the vendor's own telemetry and error reporting (R38, withdrawn), every hosted capability.

## Hints (may be stale)

`crates/ryuzi-engine/src/adapters/output/git/local/probe.rs` removes the `OTEL_*` variables. The reference evidence is `chunk-w5hzhzjk.js` (`otelHeadersHelper`) and `chunk-6jpmprpd.js` (`CLAUDE_CODE_ENABLE_TELEMETRY`).

## Open questions

None.
