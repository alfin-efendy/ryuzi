---
id: f08-actions-and-tools/09
type: story
title: "ToolSearch follows the tool search variables"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [tools/tool-search]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: ToolSearch follows the tool search variables

## Outcome

Deferred tools are offered and loaded as `ENABLE_TOOL_SEARCH` and the upfront tools variable decide, within the deviation of ADR 0058. Demo path: set each variable in a print run and compare the offered tools and the lookup results with the recordings.

## Why

Ryuzi reads `ENABLE_TOOL_SEARCH` only for the value `false` (`with_tool_search` in `crates/ryuzi-engine/src/application/tools.rs`), and the other values and the other tool search variables are not measured. Spec: f08-actions-and-tools R22.

The variables, by the comparator's source (chunk names are the reference's):

| Comparator's name | Ryuzi's name | What the source shows |
|---|---|---|
| `ENABLE_TOOL_SEARCH` | `ENABLE_TOOL_SEARCH` | It carries no `CLAUDE_` prefix, so [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md) keeps its name. `false` switches tool search off; `true` and an unset or other value switch it on; `auto` and `auto:N` switch it on above a threshold of N percent (10 for `auto`), where `auto:0` acts as on and `auto:100` as off; an `auto:` value that is not a number is logged as invalid (`chunk-474djnev.js`, functions `p3a` and `fge`). |
| `CLAUDE_CODE_UPFRONT_TOOLS` | `RYUZI_UPFRONT_TOOLS` | A list of tool names or patterns that are sent upfront and not deferred (`chunk-apeq4vjx.js`, the telemetry name `host_upfront_tools`). A host sets it. |
| `CLAUDE_CODE_INLINE_TOOLS` | `RYUZI_INLINE_TOOLS` | By the source it turns on an Anthropic request beta (`chunk-48dbct1s.js`, functions `itl` and `SDt`) and is not read by the tool search code. |
| `CLAUDE_CODE_DROP_UNAVAILABLE_DEFERRED_TOOL` | `RYUZI_DROP_UNAVAILABLE_DEFERRED_TOOL` | It belongs to the resume of a call that a hook deferred, not to ToolSearch (`chunk-jweyq8hm.js`). |
| `CLAUDE_CODE_DISABLE_DEFERRED_TOOL_RESUME` | `RYUZI_DISABLE_DEFERRED_TOOL_RESUME` | The same: it stops a resumed Session from running a call that a hook deferred (`chunk-apeq4vjx.js`, the record `resume_deferred_call_not_run`). |

The last two variables act on a call that a hook deferred. f10-extensions-and-hooks/53 builds the hook decision `defer` and its resume, so this ticket does not build them. `ENABLE_TOOL_SEARCH=false` is recorded in `tests/fixtures/context/tool-search-switches-print.json` (case `s6-false`) and in `tests/fixtures/protocols/mcp-toolsearch-off-print.json`, which also records the value `auto` (case `ts-env-auto`) and says that its other values are not covered.

Names, by ADR 0004: each `CLAUDE_CODE_<X>` becomes `RYUZI_<X>`, and Ryuzi never reads the `CLAUDE_` name. A recording sets the comparator's name, and a Ryuzi test sets the Ryuzi name.

## Interfaces

Consumes (exists at this ticket's base):
- The ToolSearch tool, its discovery switch and its `select:` and keyword lookups (`apps/cli/tests/tool_loop.rs`, `tool_search_print`, `tool_search_disabled` and `tool_search_reopens_in_print`, existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference is recorded as fixtures, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in a print run with a tool server that offers deferred tools: `ENABLE_TOOL_SEARCH` set to `true`, to `auto:0`, to `auto:50`, to `auto:100` and to `auto:x`; `CLAUDE_CODE_UPFRONT_TOOLS` naming one of the server's tools and one built-in tool; and `CLAUDE_CODE_INLINE_TOOLS` set to true and to false. Each fixture states the tools the request offers, the request's beta list and the result of a `select:` lookup and of a keyword lookup. For the upfront tools variable and the inline tools variable the fixture states whether the variable has any effect in a print run. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each `ENABLE_TOOL_SEARCH` value of AC1, when a Session starts and a `select:` lookup and a keyword search run, then the offered tools and the results equal the recording, as far as ADR 0058 allows. Given `RYUZI_UPFRONT_TOOLS`, then the named tools are offered upfront as recorded, or the ledger gap of AC3 says that the recording shows no effect. Given the `CLAUDE_` name set and the `RYUZI_` name unset, then nothing changes. Verify: a test at the print seam compares the fixtures, and a unit test covers the `CLAUDE_` name.
- [ ] AC3 The ledger row of R22 in `ledger.md` has the state `partial`, with the new tests as proof and a gap that names `CLAUDE_CODE_DROP_UNAVAILABLE_DEFERRED_TOOL` and `CLAUDE_CODE_DISABLE_DEFERRED_TOOL_RESUME` (they act on the hook decision `defer` of f10-extensions-and-hooks/53), and `CLAUDE_CODE_INLINE_TOOLS` and `CLAUDE_CODE_UPFRONT_TOOLS` where AC1 found no effect in a print run. The stale words "neither measured nor read" are gone from the gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider and a tool server, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: tools/tool-search.
Touches shared: none.
Out of scope: `--tools` (10), and the hook decision `defer` with the resume of a deferred call.

## Open questions

None.
