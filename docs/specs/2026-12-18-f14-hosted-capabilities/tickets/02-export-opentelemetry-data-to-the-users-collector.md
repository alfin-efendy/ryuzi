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

What the reference's source shows for a print run (chunk names are the reference's). The recording confirms or corrects each point.

- Metrics go out when `CLAUDE_CODE_ENABLE_TELEMETRY` is true and `OTEL_METRICS_EXPORTER` names an exporter. Logs need `OTEL_LOGS_EXPORTER` in the same way. The exporter kinds are `otlp`, `console`, `prometheus` and `none` (`chunk-dqefgtkm.js`, `initializeTelemetry`).
- Traces need `OTEL_TRACES_EXPORTER` and also `CLAUDE_CODE_ENHANCED_TELEMETRY_BETA` or `ENABLE_ENHANCED_TELEMETRY_BETA` set to a true value (`chunk-7jgcb0kw.js`, `DJo`). A run with only the metrics exporter, as in the spec's example for R32, sends metrics and nothing else.
- The OTLP protocols are `grpc`, `http/json` and `http/protobuf`. When a valid endpoint is set and no protocol is, the protocol is `http/protobuf`. The defaults are 60000 ms for the metrics interval, 5000 ms for the logs and traces intervals, 5000 ms for the flush timeout and 2000 ms for the shutdown timeout (`chunk-dqefgtkm.js`).
- `OTEL_LOG_RAW_API_BODIES` has two modes: a value that starts with `file:` writes the bodies as files in that folder with an `index.jsonl`, and any other true value puts them in the events (`chunk-apeq4vjx.js`, `yFi`).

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

Text that goes to the Provider is a different case. [ADR 0025](../../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) keeps tool names, input keys and short functional results. The longer prose that Ryuzi sends to the Provider (the system prompt, the tool descriptions) is Ryuzi's own wording and is not copied from the reference. A telemetry event can carry that text: with `OTEL_LOG_RAW_API_BODIES` it holds the whole request and response. So the functional part of such an event is compared verbatim, and its prose by the facts it carries.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build, started only through the probe harness, in a print run against its scripted mock Provider with no sign-in and a local collector that records what it receives, when the run ends, then a fixture holds what the collector received. Two runs are recorded. Run A has `CLAUDE_CODE_ENABLE_TELEMETRY=1`, `OTEL_METRICS_EXPORTER=otlp` and `OTEL_EXPORTER_OTLP_ENDPOINT` set to the collector. Run B adds `OTEL_LOGS_EXPORTER=otlp`, `OTEL_TRACES_EXPORTER=otlp` and `CLAUDE_CODE_ENHANCED_TELEMETRY_BETA=1`. For each metric, event and span the fixture holds its name, unit, attribute keys and attribute types, and the resource attributes. It also holds the mock's scripted reply. It marks the values that name the product, the values that change from run to run, and each event that reports a capability that `spec.md` defers or withdraws or that [ADR 0016](../../../adr/0016-no-remote-managed-settings-or-policy-requests.md) leaves out. Verify: the fixtures exist in `tests/fixtures/` in the form of the existing ones, their `evidenceId` names the measuring run, and the ledger row of R32 changes to `measured` with the fixtures as proof.
- [ ] AC2 Given runs A and B of AC1 with Ryuzi, using `RYUZI_ENABLE_TELEMETRY=1`, `RYUZI_ENHANCED_TELEMETRY_BETA=1`, the unchanged `OTEL_*` names and the same scripted reply, when each run ends, then the collector's record equals the fixture after the fixture's normalizations. The values that name the product are Ryuzi's, by the rule in Why. An event that carries text sent to the Provider is compared as Why says. Verify: a test at the executable seam compares the collector's record with each fixture.
- [ ] AC3 Given a run of Ryuzi with the variables of one of the groups below set as the recording sets them, when the run ends, then Ryuzi's export follows the recording. Verify: one test per group at the executable seam, with the group's variables under Ryuzi's names. The groups are (a) to (i) below.
  - (a) The enable variable, the two enhanced-telemetry-beta names, `RYUZI_DISABLE_OTEL_EVENT_SKIP` and `RYUZI_ENABLE_FEEDBACK_SURVEY_FOR_OTEL`.
  - (b) The exporters `otlp`, `console`, `prometheus` and `none` for each signal, and `OTEL_EXPORTER_PROMETHEUS_HOST`.
  - (c) `OTEL_EXPORTER_OTLP_ENDPOINT` and `OTEL_EXPORTER_OTLP_PROTOCOL`, each with its per-signal forms.
  - (d) `OTEL_EXPORTER_OTLP_HEADERS` with its per-signal forms, `otelHeadersHelper` and `RYUZI_OTEL_HEADERS_HELPER_DEBOUNCE_MS`.
  - (e) `OTEL_EXPORTER_OTLP_TIMEOUT` with its per-signal forms, the three export intervals, the flush and shutdown timeouts, and `OTEL_EXPORTER_OTLP_METRICS_TEMPORALITY_PREFERENCE`.
  - (f) `OTEL_ATTRIBUTE_VALUE_LENGTH_LIMIT`, `OTEL_LOGRECORD_ATTRIBUTE_VALUE_LENGTH_LIMIT`, `OTEL_SPAN_ATTRIBUTE_VALUE_LENGTH_LIMIT` and `RYUZI_OTEL_CONTENT_MAX_LENGTH`.
  - (g) `OTEL_LOG_USER_PROMPTS`, `OTEL_LOG_ASSISTANT_RESPONSES`, `OTEL_LOG_TOOL_DETAILS`, `OTEL_LOG_TOOL_CONTENT`, `OTEL_LOG_RAW_API_BODIES` in both its modes, and `OTEL_LOG_MANAGED_SETTINGS`. For `OTEL_LOG_RAW_API_BODIES` the body is the one Ryuzi's adapter sent to and received from its Provider. The Model name, the roles and user texts, the tool names and input keys and the short tool results are compared verbatim. The system prompt and the tool descriptions are compared only by the facts they carry.
  - (h) `OTEL_RESOURCE_ATTRIBUTES` and `OTEL_RESOURCE_INCLUDE_HOST`.
  - (i) `RYUZI_OTEL_DIAG_STDERR`.

  A variable or protocol that the harness cannot record, or that acts on a capability Ryuzi does not have, is named in the fixture's notes. Its test follows the source of the reference, and the ledger gap names it.
- [ ] AC4 Given the exporter and endpoint of AC2 and a collector, when `RYUZI_ENABLE_TELEMETRY` is set, then the collector receives a connection and data. When the same run has that variable unset, or set to a value that the recording shows as off, or has only `CLAUDE_CODE_ENABLE_TELEMETRY` set, then the collector receives no connection and no data. Verify: a test at the executable seam runs the pair, with a collector that fails the test on any connection in the off runs.
- [ ] AC5 The ledger row of R32 has the state `delivered` with the new tests and the fixtures as proof and no gap. Where AC3 names a variable, protocol or attribute that it could not record or that has no capability behind it in Ryuzi, the state is `partial` and the gap names exactly those. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, environment, pipes and a fresh profile, observed through what a local collector receives, against the mock Provider. The collector is the test's own: a loopback server that records each request, and for `grpc` one that speaks gRPC.

## Edge cases to pin

- The git probe removes the `OTEL_*` and `ANT_OTEL_*` variables before git starts (`crates/ryuzi-engine/src/adapters/output/git/local/probe.rs`); the export must not change that.
- A headers helper that fails or prints nothing. The reference tells apart a helper that exits with an error, one that prints nothing and one whose output is not headers (`chunk-w0bfrqcc.js`: `non-zero-exit`, `empty`, `unusable_output`). Ryuzi follows what the recording shows.
- An endpoint that refuses the connection: the print run still ends with its own status.
- An endpoint that accepts the connection and never answers: the run ends within the flush and shutdown timeouts, 5000 ms and 2000 ms by the source (`chunk-dqefgtkm.js`).
- `DISABLE_TELEMETRY` and `DO_NOT_TRACK` set beside the enable variable. The source's `isTelemetryEnabled` reads only the enable variable, and the recording shows whether the export still happens.
- A telemetry variable set in the `env` of a project settings file. By the source the reference ignores one that turns telemetry on there and keeps one that turns it off (`chunk-6jpmprpd.js`, `fca`). The recording confirms it, and Ryuzi follows.

## Scope

Owns: telemetry/otel-export.
Touches shared: the print run's end-of-run hook, the environment reader.
Out of scope: the vendor's own telemetry and error reporting (R38, withdrawn), every hosted capability, and attributes that the reference takes from a vendor sign-in, because the recording has no sign-in (the ledger gap names them).

## Hints (may be stale)

`crates/ryuzi-engine/src/adapters/output/git/local/probe.rs` removes the `OTEL_*` variables. The reference evidence is `chunk-w5hzhzjk.js` (`otelHeadersHelper`) and `chunk-6jpmprpd.js` (`CLAUDE_CODE_ENABLE_TELEMETRY`). The export code is in `chunk-dqefgtkm.js`, its `grpc` exporter in `chunk-syhs84qr.js`, and the `prometheus` exporter in `chunk-0chtp29n.js`.

The harness is described in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`. It starts the reference in print mode and in a terminal, on loopback, with no sign-in and no package install, and its Python has no gRPC. So the recording covers `http/json`, `http/protobuf`, `console` and `prometheus` (set `OTEL_EXPORTER_PROMETHEUS_HOST` to `127.0.0.1` there). The `grpc` protocol rests on the source and on a gRPC collector in Ryuzi's own test. A headers helper starts a shell, which the harness's sandbox cannot do, so that case is written and marked for a run outside the sandbox, as the header's last section says. The fixture holds decoded fields and never raw captures (`CONTRIBUTING.md`).

## Open questions

None.
