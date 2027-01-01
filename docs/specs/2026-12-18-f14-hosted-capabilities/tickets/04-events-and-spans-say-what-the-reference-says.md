---
id: f14-hosted-capabilities/04
type: story
title: "Telemetry events and spans say what the reference says"
status: ready-for-agent
blocked_by: [02]
covers: [R32]
areas: [telemetry/otel-content]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Telemetry events and spans say what the reference says

## Outcome

Each request, tool call, skill and plugin is an event or a span with the attributes of 2.1.358, and prompts, replies, tool details and bodies go out only when their switch says so. Demo path: run a print Turn with the log exporter on a local collector, once as it is and once with `OTEL_LOG_USER_PROMPTS=1`, and compare the two records.

## Why

02 sends the signals. What they say was read from 2.1.337, and eleven entries of the changelog changed it since. Spec: f14-hosted-capabilities R32.

New switches:

- 2.1.346: `OTEL_LOG_SYSTEM_PROMPTS` puts custom and appended system prompts on trace spans; off by default.
- 2.1.352: `OTEL_LOG_TOOL_NAMES` logs tool server, skill and plugin names, without tool inputs, in the tool, `skill_activated` and `plugin_loaded` events.
- 2.1.346: `OTEL_LOG_TOOL_DETAILS` also puts the names of the offered tools on trace spans.
- 2.1.354: `OTEL_LOG_ASSISTANT_RESPONSES=0` also leaves `response.model_output` off the request spans.

New or changed attributes:

- 2.1.349: an `api_request` event for stopped and retried replies, background requests and start-up checks, with `request_status` for a reply that ended early. Each try has an event of its own with its own `cost_usd`. The `llm_request` spans hold the tokens of retried, failed and stopped replies.
- 2.1.347: on `llm_request` spans `gen_ai.request.model` drops the `[1m]` tag, and `gen_ai.response.id` is the message ID, absent on failed requests.
- 2.1.346: `error.type`, the request's settings and the tool names on spans; a failed Turn has the status error.
- 2.1.345: `canonical_model`, each request's cost and context window size, and an event for a plugin that does not load.
- 2.1.348: third-party plugin and skill names in cost, token and request data, for a user who is signed in to the vendor. Ryuzi names them for nobody unless `OTEL_LOG_TOOL_NAMES` or `OTEL_LOG_TOOL_DETAILS` asks for it, because it has no such sign-in.

`OTEL_LOG_RAW_API_BODIES` has two modes: a value that starts with `file:` writes the bodies as files in that folder with an `index.jsonl`, and any other true value puts them in the events (`chunk-apeq4vjx.js`, `yFi`).

`CLAUDE_CODE_PROPAGATE_TRACEPARENT`, as `RYUZI_PROPAGATE_TRACEPARENT`, puts the `traceparent` header of the user's own trace on a Provider request (`chunk-apeq4vjx.js`, `JHa`). The names follow the rule of 02: `OTEL_*` names stay as they are, and a value that names the product names `ryuzi`.

## Interfaces

Consumes (exists at this ticket's base):
- `the OpenTelemetry export of a run: its meter, its event log and its tracer, with the exporters of each signal` (from 02)
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/telemetry/events-and-spans-print.json with a local collector and no sign-in. One Turn with a tool call, one with a tool server's tool, a skill and a plugin, one whose first request fails and is tried again, one that is stopped, one whose request fails for good, and a start with a plugin that does not load; on a Model whose name carries `[1m]` and on one that does not. Each of these switches is unset, on and off in one run: `OTEL_LOG_USER_PROMPTS`, `OTEL_LOG_ASSISTANT_RESPONSES`, `OTEL_LOG_TOOL_DETAILS`, `OTEL_LOG_TOOL_CONTENT`, `OTEL_LOG_TOOL_NAMES`, `OTEL_LOG_SYSTEM_PROMPTS`, `OTEL_LOG_MANAGED_SETTINGS` and both modes of `OTEL_LOG_RAW_API_BODIES`. The fixture holds each event and span with its name, its keys and the types of their values, and marks a value that names the product or changes from run to run. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given the Turns of AC1, then Ryuzi's events and spans equal the fixture in name, order, keys and types, with one `api_request` event for each try and its own cost. Verify: a test at the executable seam compares the collector's record.
- [ ] AC3 Given each switch, then the content that it governs is in the record or not as recorded, and with every switch unset no prompt, reply, system prompt, tool input or file path is in it beyond what the recording holds. Verify: a test for each switch, and a search of the record for a marker text put into each of them.
- [ ] AC4 Given `OTEL_LOG_RAW_API_BODIES`, then the body is the one that Ryuzi's adapter sent to its Provider and got back, without the credential. The Model name, the roles, the user's texts, the tool names, the input keys and the short results are compared verbatim, and the system prompt and the tool descriptions by the facts they carry (ADR 0025). Verify: a test compares both modes and searches the record for the key of the run.
- [ ] AC5 Given `OTEL_ATTRIBUTE_VALUE_LENGTH_LIMIT`, `OTEL_LOGRECORD_ATTRIBUTE_VALUE_LENGTH_LIMIT`, `OTEL_SPAN_ATTRIBUTE_VALUE_LENGTH_LIMIT` or `RYUZI_OTEL_CONTENT_MAX_LENGTH`, then a longer value is cut as recorded. Verify: a test for each.
- [ ] AC6 Given `RYUZI_PROPAGATE_TRACEPARENT` and a trace in `TRACEPARENT`, then the Provider's request holds the header as recorded, and without the variable it holds none. Verify: a test reads the request of the mock Provider.
- [ ] AC7 The ledger row of R32 cites the new fixture and tests and no longer names this part in its gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, environment, pipes and a fresh profile, observed through what a local collector receives, against the mock Provider.

## Edge cases to pin

- A prompt, a tool input or a body that holds a credential which Ryuzi knows: the credential is masked in the event and in the file, as in a Session record (ADR 0054), also with the switch on.
- An event of a capability that Ryuzi does not have, such as auto mode's checks, is left out and named in the fixture's notes.

## Scope

Owns: telemetry/otel-content.
Touches shared: the request, tool and skill paths, one call in each.
Out of scope: the exporters and the metrics (02), and the way to the collector (05).

## Open questions

None.
