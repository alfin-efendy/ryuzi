---
id: f14-hosted-capabilities/05
type: story
title: "The export reaches a collector with headers, certificates and retries"
status: ready-for-agent
blocked_by: [02]
covers: [R32]
areas: [telemetry/otel-transport]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: The export reaches a collector with headers, certificates and retries

## Outcome

The export carries the headers that the user or a helper program gives, trusts the user's certificate, tries again when the collector cannot be reached, and never holds up the end of a run longer than its timeout. Demo path: start a local collector with a self-made certificate three seconds after the run begins, and see the data arrive.

## Why

02 sends to an open endpoint on loopback. A real collector asks for a header or a certificate. Spec: f14-hosted-capabilities R32.

Static reading of 2.1.337, which the recording confirms or corrects:

- The variables `OTEL_EXPORTER_OTLP_CERTIFICATE`, `OTEL_EXPORTER_OTLP_CLIENT_CERTIFICATE` and `OTEL_EXPORTER_OTLP_CLIENT_KEY` with their forms for each signal (`chunk-dqefgtkm.js`, `chunk-x2qa0apw.js`), `OTEL_EXPORTER_OTLP_COMPRESSION` with `gzip` (`chunk-x2qa0apw.js`) and `OTEL_EXPORTER_OTLP_INSECURE` for `grpc` (`chunk-syhs84qr.js`).
- The setting `otelHeadersHelper` names a program that prints headers. The reference tells apart a helper that exits with an error, one that prints nothing and one whose output is not headers (`chunk-w0bfrqcc.js`).
- The defaults are 60000 ms for the metrics interval, 5000 ms for the logs and traces intervals, 5000 ms for the flush timeout and 2000 ms for the shutdown timeout (`chunk-dqefgtkm.js`).

What later versions mended or added, which Ryuzi takes: 2.1.347 retries an export over HTTP when the collector cannot be reached, and takes IPv6 addresses and `user:password@` in an endpoint; 2.1.348 exports over gRPC with TLS to a collector that is named by its IP address.

The names follow the rule of 02: `OTEL_*` names and the setting stay as they are, and `CLAUDE_CODE_OTEL_<X>` becomes `RYUZI_OTEL_<X>`.

## Interfaces

Consumes (exists at this ticket's base):
- `the OpenTelemetry export of a run: its meter, its event log and its tracer, with the exporters of each signal` (from 02)
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/telemetry/export-transport-print.json with a local collector: `OTEL_EXPORTER_OTLP_HEADERS` and its forms for each signal; a headers helper that prints headers, prints nothing, prints text and fails, with the debounce variable; an endpoint with `user:password@` and one at `[::1]`; a collector with a certificate of the test's own, with and without the certificate variables, and one that asks for a client's certificate; `gzip`; a collector that refuses the connection, that starts three seconds late, that answers 503 twice, and that never answers; the three intervals, the timeouts of each signal, the flush and shutdown timeouts and the metrics' temporality. Each case records what the collector got and when, stderr, and how long the run took. A headers helper starts a shell, so that case runs outside the harness sandbox. `grpc` rests on the source, because the harness has no gRPC. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given each form of headers, then the collector gets them as recorded, the helper runs as often as recorded, and a helper that fails is told as recorded and stops no run. Verify: a test at the executable seam for each.
- [ ] AC3 Given a certificate of the user's own, then the export goes out with it and is refused without it, over `http/protobuf` and over `grpc`, also for a collector that is named by its IP address. Given a client's certificate and key, then the collector gets them. Verify: a test at the executable seam with a TLS collector on loopback.
- [ ] AC4 Given an endpoint with `user:password@`, then the collector gets the matching `Authorization` header, and the password is in no log and no error text. Given an IPv6 address, then the export reaches it. Verify: a test at the executable seam for each.
- [ ] AC5 Given a collector that is late or answers 503, then the export is tried again as recorded and arrives once. Given one that refuses or never answers, then the run ends with its own exit status within the flush and shutdown timeouts. Verify: a test at the executable seam with a clock.
- [ ] AC6 Given each interval, timeout and the temporality, then the collector's record follows the recording. Verify: one test for each, with short values.
- [ ] AC7 The ledger row of R32 cites the new fixture and tests. It has the state `delivered` when 04 is done too, and otherwise its gap names 04. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec, observed through what a local collector receives. The collector is the test's own: a loopback server with and without TLS, and for `grpc` one that speaks gRPC.

## Edge cases to pin

- A proxy from the environment: the export goes to the collector as the recording sends it.
- A project settings file that sets a header or an endpoint: 02 settles which telemetry variables a project may set.

## Scope

Owns: telemetry/otel-transport.
Touches shared: the end of a run (the flush).
Out of scope: what the signals say (04), and the vendor's own telemetry (R38, withdrawn).

## Open questions

None.
