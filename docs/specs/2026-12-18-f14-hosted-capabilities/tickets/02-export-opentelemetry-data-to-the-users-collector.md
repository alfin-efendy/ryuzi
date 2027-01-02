---
id: f14-hosted-capabilities/02
type: story
title: "Metrics, logs and traces reach the user's own collector"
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

# 02: Metrics, logs and traces reach the user's own collector

## Outcome

With telemetry turned on, Ryuzi sends metrics, logs and traces to the user's own collector, with the exporters, endpoints, protocols and resource attributes that the `OTEL_*` variables set, and with telemetry off it opens no connection. Demo path: run a print turn with the telemetry variables set against a local collector and see the data it received.

## Why

R32 is `unmeasured`: nothing records what the reference exports, and Ryuzi exports nothing. This ticket builds the export itself. 04 builds what the events and spans say and the switches for their content, and 05 the headers, the certificates and the limits of time. Spec: f14-hosted-capabilities R32.

What the reference's source shows for a print run (chunk names are the reference's). The recording confirms or corrects each point.

- Metrics go out when `CLAUDE_CODE_ENABLE_TELEMETRY` is true and `OTEL_METRICS_EXPORTER` names an exporter. Logs need `OTEL_LOGS_EXPORTER` in the same way. The exporter kinds are `otlp`, `console`, `prometheus` and `none` (`chunk-dqefgtkm.js`, `initializeTelemetry`).
- Traces need `OTEL_TRACES_EXPORTER` and also `CLAUDE_CODE_ENHANCED_TELEMETRY_BETA` or `ENABLE_ENHANCED_TELEMETRY_BETA` set to a true value (`chunk-7jgcb0kw.js`, `DJo`). A run with only the metrics exporter, as in the spec's example for R32, sends metrics and nothing else.
- The OTLP protocols are `grpc`, `http/json` and `http/protobuf`. When a valid endpoint is set and no protocol is, the protocol is `http/protobuf`. With neither an endpoint nor a protocol nothing is sent, and with a protocol and no endpoint the export goes to port 4318 of `localhost`. The metrics are sent as delta sums unless `OTEL_EXPORTER_OTLP_METRICS_TEMPORALITY_PREFERENCE` asks for cumulative ones (`otel-variables-print.json`). An unknown exporter or protocol sends nothing at all, without a message, and the run goes on. The defaults are 60000 ms for the metrics interval, 5000 ms for the logs and traces intervals, 5000 ms for the flush timeout and 2000 ms for the shutdown timeout (`chunk-dqefgtkm.js`).
- Six switches decide which attributes the metrics carry: `OTEL_METRICS_INCLUDE_SESSION_ID`, `OTEL_METRICS_INCLUDE_ACCOUNT_UUID` and `OTEL_METRICS_INCLUDE_RESOURCE_ATTRIBUTES` are on, and `OTEL_METRICS_INCLUDE_VERSION`, `OTEL_METRICS_INCLUDE_ENTRYPOINT` and `OTEL_METRICS_INCLUDE_REPOSITORY` are off (`chunk-v3g1848h.js`).
- `OTEL_SERVICE_NAME` names the service, and the `prometheus` exporter listens on `OTEL_EXPORTER_PROMETHEUS_PORT`, 9464 by default (`chunk-0chtp29n.js`). `OTEL_TRACES_SAMPLER` chooses which traces go out (`chunk-dqefgtkm.js`).

Faults of 2.1.337 that later versions mended, and that Ryuzi does not copy: metrics left out background requests (2.1.349), and the active time counted the time that a computer slept during a reply (2.1.345).

Names, by [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md): each `CLAUDE_CODE_<X>` becomes `RYUZI_<X>`, and Ryuzi never reads the `CLAUDE_` name. A recording sets the comparator's name, and a Ryuzi test sets the Ryuzi name.

| Comparator's name | Ryuzi's name |
|---|---|
| `CLAUDE_CODE_ENABLE_TELEMETRY` | `RYUZI_ENABLE_TELEMETRY` |
| `CLAUDE_CODE_ENHANCED_TELEMETRY_BETA` | `RYUZI_ENHANCED_TELEMETRY_BETA` |
| `CLAUDE_CODE_OTEL_CONTENT_MAX_LENGTH`, `CLAUDE_CODE_OTEL_DIAG_STDERR`, `CLAUDE_CODE_OTEL_FLUSH_TIMEOUT_MS`, `CLAUDE_CODE_OTEL_HEADERS_HELPER_DEBOUNCE_MS`, `CLAUDE_CODE_OTEL_SHUTDOWN_TIMEOUT_MS` | the same names with `RYUZI_` in place of `CLAUDE_CODE_` |
| `CLAUDE_CODE_DISABLE_OTEL_EVENT_SKIP`, `CLAUDE_CODE_ENABLE_FEEDBACK_SURVEY_FOR_OTEL` | `RYUZI_DISABLE_OTEL_EVENT_SKIP`, `RYUZI_ENABLE_FEEDBACK_SURVEY_FOR_OTEL` |
| every `OTEL_*` name, `ENABLE_ENHANCED_TELEMETRY_BETA` | unchanged: they carry no `CLAUDE_` prefix, as `f08-actions-and-tools/09` reads ADR 0004 for `ENABLE_TOOL_SEARCH` |

The setting key `otelHeadersHelper` keeps its name. `crates/ryuzi-engine/src/adapters/output/settings.rs` already lists it among the known keys.

Values that name the product, by [ADR 0037](../../../adr/0037-keep-protocol-keys-and-substitute-product-values.md)'s rule and [ADR 0003](../../../adr/0003-substitute-identity-in-root-help.md): Ryuzi keeps every key, unit and type of the export, and a value that names the product (`claude_code`, `claude-code`, `com.anthropic.claude_code`) names `ryuzi` in the same place. For example, the metric `claude_code.session.count` becomes `ryuzi.session.count`, and the service name `claude-code` becomes `ryuzi`. The reference's metric names are `claude_code.active_time.total`, `claude_code.code_edit_tool.decision`, `claude_code.commit.count`, `claude_code.cost.usage`, `claude_code.lines_of_code.count`, `claude_code.pull_request.count`, `claude_code.session.count` and `claude_code.token.usage` (`chunk-1fxgzmkf.js`).

Text that goes to the Provider is a different case, which 04 meets. [ADR 0025](../../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) keeps tool names, input keys and short functional results. The longer prose that Ryuzi sends to the Provider (the system prompt, the tool descriptions) is Ryuzi's own wording and is not copied from the reference. A telemetry event can carry that text: with `OTEL_LOG_RAW_API_BODIES` it holds the whole request and response. So the functional part of such an event is compared verbatim, and its prose by the facts it carries.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 04 and 05 build on it):
- `the OpenTelemetry export of a run: its meter, its event log and its tracer, with the exporters of each signal`

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/telemetry/otel-export-print.json` holds what a local collector received in runs A and B, in `http/protobuf` and `http/json`, and in runs with failed tools, commits and retries; `tests/fixtures/telemetry/otel-variables-print.json` holds the variables of AC3, a collector that fails and the `env` of the settings files, from 2.1.358. Verify: the fixtures exist and name the build, and `make docs-check` accepts them.
- [ ] AC2 Given runs A and B of AC1 with Ryuzi, and the attributes that 04 builds left out of the comparison by name, using `RYUZI_ENABLE_TELEMETRY=1`, `RYUZI_ENHANCED_TELEMETRY_BETA=1`, the unchanged `OTEL_*` names and the same scripted reply, when each run ends, then the collector's record equals the fixture after the fixture's normalizations. The values that name the product are Ryuzi's, by the rule in Why. An event that carries text sent to the Provider is compared as Why says. Verify: a test at the executable seam compares the collector's record with each fixture.
- [ ] AC3 Given a run of Ryuzi with the variables of one of the groups below set as the recording sets them, when the run ends, then Ryuzi's export follows the recording. Verify: one test per group at the executable seam, with the group's variables under Ryuzi's names. The groups are (a) to (e) below.
  - (a) The enable variable, the two enhanced-telemetry-beta names, `RYUZI_DISABLE_OTEL_EVENT_SKIP` and `RYUZI_ENABLE_FEEDBACK_SURVEY_FOR_OTEL`.
  - (b) The exporters `otlp`, `console`, `prometheus` and `none` for each signal, `OTEL_EXPORTER_PROMETHEUS_HOST` and `OTEL_EXPORTER_PROMETHEUS_PORT`.
  - (c) `OTEL_EXPORTER_OTLP_ENDPOINT` and `OTEL_EXPORTER_OTLP_PROTOCOL`, each with its per-signal forms.
  - (d) `OTEL_RESOURCE_ATTRIBUTES`, `OTEL_RESOURCE_INCLUDE_HOST`, `OTEL_SERVICE_NAME`, the six `OTEL_METRICS_INCLUDE_*` switches and `OTEL_TRACES_SAMPLER`.
  - (e) `RYUZI_OTEL_DIAG_STDERR`.

  A variable or protocol that the harness cannot record, or that acts on a capability Ryuzi does not have, is named in the fixture's notes. Its test follows the source of the reference, and the ledger gap names it.
- [ ] AC4 Given the exporter and endpoint of AC2 and a collector, when `RYUZI_ENABLE_TELEMETRY` is set, then the collector receives a connection and data. When the same run has that variable unset, or set to a value that the recording shows as off (empty, `0`, `false` or `2`; `1`, `true`, `TRUE`, `yes` and `on` are on), or has only `CLAUDE_CODE_ENABLE_TELEMETRY` set, then the collector receives no connection and no data. Verify: a test at the executable seam runs the pair, with a collector that fails the test on any connection in the off runs.
- [ ] AC5 Given a request that Ryuzi makes in the background, such as a title or a summary, then the token and cost metrics count it. Given a reply during which the clock jumps by an hour, as it does when the computer sleeps, then the active time does not grow by that hour. Verify: a test at the executable seam for the first, and a unit test with a clock of its own for the second.
- [ ] AC6 The ledger row of R32 has the state `partial` with the new tests and the fixtures as proof and a gap that names what 04 and 05 still build, and each variable, protocol or attribute that AC3 could not record or that has no capability behind it in Ryuzi. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC7 The ledger row of R32 changes to `measured` with the fixtures of AC1 as proof, until AC6 replaces that state. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, environment, pipes and a fresh profile, observed through what a local collector receives, against the mock Provider. The collector is the test's own: a loopback server that records each request, and for `grpc` one that speaks gRPC.

## Edge cases to pin

- The git probe removes the `OTEL_*` and `ANT_OTEL_*` variables before git starts (`crates/ryuzi-engine/src/adapters/output/git/local/probe.rs`); the export must not change that.
- An endpoint that refuses the connection: the print run still ends with its own status.
- `DISABLE_TELEMETRY` and `DO_NOT_TRACK` set beside the enable variable do not stop the export (`run-b`, `run-b-do-not-track`).
- The `env` of a project or local settings file cannot turn telemetry on, and `CLAUDE_CODE_ENABLE_TELEMETRY=0` there does not turn it off. It can set an exporter to `none` only when the process environment does not set that variable. Its endpoint does not replace one from the environment. Its `OTEL_SERVICE_NAME` and `OTEL_RESOURCE_ATTRIBUTES` apply. The `env` of the user file and of `--settings` turns telemetry on and off (`otel-variables-print.json`, the cases named `*-env-*`). Ryuzi follows.
- A refused or failing collector changes neither the reply nor the exit status, and writes nothing. With `CLAUDE_CODE_OTEL_DIAG_STDERR=1` it writes lines that begin `[3P telemetry] OTEL diag error: ` (`refused-endpoint-diag`, `collector-400-diag`).
- Resource attributes are also put on every data point, event and span, unless `OTEL_METRICS_INCLUDE_RESOURCE_ATTRIBUTES` is off. The include switches for the session id, the version and the entry point act on events and spans too (`resource-attributes`, `resource-attributes-off`, `metrics-switches-flipped`).
- The `console` exporter writes to standard output after the reply, and writes nothing with `--output-format json` (`exporters-console`, `exporters-console-json-output`). The `prometheus` exporter answers on `/metrics`, on port 9464 by default, and `prometheus` as a logs or traces exporter sends nothing (`prometheus`, `prometheus-default-port`, `prometheus-logs-traces`).
- The comparator sends one `plugin_loaded` event for each plugin that ships inside it. Ryuzi sends one only for a plugin that it has.

## Scope

Owns: telemetry/otel-export.
Touches shared: the print run's end-of-run hook, the environment reader.
Out of scope: the content of the events and spans and its switches (04), the headers, certificates, retries, intervals and timeouts (05), the vendor's own telemetry and error reporting (R38, withdrawn), every hosted capability, and attributes that the reference takes from a vendor sign-in, because the recording has no sign-in (the ledger gap names them).

## Hints (may be stale)

`crates/ryuzi-engine/src/adapters/output/git/local/probe.rs` removes the `OTEL_*` variables. The reference evidence is `chunk-w5hzhzjk.js` (`otelHeadersHelper`) and `chunk-6jpmprpd.js` (`CLAUDE_CODE_ENABLE_TELEMETRY`). The export code is in `chunk-dqefgtkm.js`, its `grpc` exporter in `chunk-syhs84qr.js`, and the `prometheus` exporter in `chunk-0chtp29n.js`.

The harness is described in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`. It starts the reference in print mode and in a terminal, on loopback, with no sign-in and no package install, and its Python has no gRPC. So the recording covers `http/json`, `http/protobuf`, `console` and `prometheus` (set `OTEL_EXPORTER_PROMETHEUS_HOST` to `127.0.0.1` there). The `grpc` protocol rests on the source and on a gRPC collector in Ryuzi's own test. The fixture holds decoded fields and never raw captures (`CONTRIBUTING.md`).

## Open questions

None.
