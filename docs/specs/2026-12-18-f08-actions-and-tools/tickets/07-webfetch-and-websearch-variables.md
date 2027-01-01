---
id: f08-actions-and-tools/07
type: story
title: "WebFetch and WebSearch follow their variables"
status: ready-for-agent
blocked_by: []
covers: [R18, R19]
areas: [tools/web]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: WebFetch and WebSearch follow their variables

## Outcome

The WebFetch tool follows the WebFetch variables for switching it off, for its cache lifetime, its deadline and its silence limit, within the deviations of ADR 0042. Demo path: set each variable in a print run against a local page and compare each result with its recording. The WebSearch row keeps its gap, which names the web search variables.

## Why

The variables of both tools are neither measured nor read. Spec: f08-actions-and-tools R18, R19.

What the harness can record is limited (`D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: loopback only, and the vendor's hosted services do not run there). A WebFetch of a local TLS page can be recorded, as `tests/fixtures/authorization/webfetch-limits-print.json` was made. The vendor's search path cannot: [ADR 0057](../../../adr/0057-send-web-search-to-a-named-search-service-for-every-model.md) sends every search to Ryuzi's own search port, with fixed limits and no Provider taking part, so there is no Ryuzi counterpart of the request that the six web search variables tune.

Names, by [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md): each `CLAUDE_CODE_<X>` becomes `RYUZI_<X>`, and Ryuzi never reads the `CLAUDE_` name. A recording sets the comparator's name, and a Ryuzi test sets the Ryuzi name.

| Comparator's name | Ryuzi's name | What the comparator's source shows |
|---|---|---|
| `CLAUDE_CODE_DISABLE_WEB_FETCH` | `RYUZI_DISABLE_WEB_FETCH` | The tool is refused with the text "WebFetch is turned off by CLAUDE_CODE_DISABLE_WEB_FETCH." (`chunk-apeq4vjx.js`, function `d6r`). The Ryuzi text names the Ryuzi variable. |
| `CLAUDE_CODE_WEBFETCH_CACHE_TTL_MS` | `RYUZI_WEBFETCH_CACHE_TTL_MS` | The cache lifetime, 900000 ms by default (`chunk-w4nt9t9s.js`). |
| `CLAUDE_CODE_WEBFETCH_DEADLINE_MS` | `RYUZI_WEBFETCH_DEADLINE_MS` | The deadline of a fetch, 300000 ms by default, capped. |
| `CLAUDE_CODE_WEBFETCH_SILENCE_MS` | `RYUZI_WEBFETCH_SILENCE_MS` | How long a fetch may receive nothing, 30000 ms by default, 0 for no limit, otherwise between 1000 ms and a cap. |

Left to the ledger gap, with the reason: `CLAUDE_CODE_WEBFETCH_USE_CCR_PROXY` and `CLAUDE_CODE_WEBSEARCH_USE_CCR_PROXY` go through the vendor's cloud-session proxy, which waits for Ryuzi's own hosts ([ADR 0076](../../../adr/0076-wait-for-ryuzis-own-hosts-for-capabilities-that-need-a-host-or-the-vendors-services.md)). `CLAUDE_CODE_WEBFETCH_MCP_TOOL` is set by a host for the child process it starts, and `CLAUDE_CODE_WEB_FETCH_AGENT` turns on a fetch through an agent (`chunk-apeq4vjx.js`, functions `$qo` and `rte`), which a local run may not reach. AC1 records what each does in the harness. `skipWebFetchPreflight` has nothing to switch off in Ryuzi (ADR 0042, Consequences).

The six web search variables are `CLAUDE_CODE_ENDPOINT_SERVES_WEB_SEARCH`, `CLAUDE_CODE_MAX_WEB_SEARCHES_PER_SESSION`, `CLAUDE_CODE_WEB_SEARCH_REFILLS_PER_HOUR`, `CLAUDE_CODE_WEB_SEARCH_FAST_ARG`, `CLAUDE_CODE_WEBSEARCH_CITATIONS` and `CLAUDE_CODE_WEBSEARCH_USE_CCR_PROXY`. No ADR says what Ryuzi does with them, so this ticket does not read them.

Words, by [ADR 0025](../../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) and [ADR 0079](../../../adr/0079-word-the-prose-sent-to-the-provider-for-each-provider.md): a refusal or error text is a short functional text and is kept, with the identity substitution. Text sent to the Provider as guidance is compared by the facts it carries.

## Interfaces

Consumes (exists at this ticket's base):
- The WebFetch tool, its permission decision, its redirect, size and cache limits and its helper-Model summary (`apps/cli/tests/tool_loop.rs`, `print_webfetch_follows_only_the_recorded_same_origin_redirects` and `print_webfetch_limits_the_html_and_helper_excerpts`, existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's WebFetch variables of the first table are recorded as fixtures, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, against a loopback TLS page, with the page's own server stalling for the deadline and the silence cases, and a second fetch of the same address for the cache case. For `CLAUDE_CODE_WEBFETCH_MCP_TOOL` and `CLAUDE_CODE_WEB_FETCH_AGENT` the fixture states whether the variable has any effect in the harness. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each variable of the first table, when a call runs against the local page, then the result text, the page requests the run sends and the number of them equal the recording, except where ADR 0042 differs: no request to a domain-check service, the User-Agent `ryuzi/<version>`, and the helper Model that summarizes. The helper request is compared by the facts it carries. Given the `CLAUDE_` name set and the `RYUZI_` name unset, then nothing changes. Verify: a test at the print seam compares the fixtures, and a unit test covers the `CLAUDE_` names.
- [ ] AC3 The ledger row of R18 in `ledger.md` has the state `partial`, with the new tests as proof and a gap that names the cloud-session proxy variable (ADR 0076) and each variable of AC1 whose recording shows no effect in the harness. The row of R19 stays `partial`, and its gap names the six web search variables as not recorded, because the harness cannot serve the vendor's search path, and not read. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider and a local TLS page, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: tools/web.
Touches shared: none.
Out of scope: the WebFetch and WebSearch prompts (16), and what Ryuzi does with the six web search variables.

## Open questions

None.
