---
id: f11-peer-and-control-protocols/12
type: story
title: "MCP timeouts, batches, waits and retries follow their variables"
status: ready-for-agent
blocked_by: []
covers: [R12]
areas: [mcp/timeouts]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: MCP timeouts, batches, waits and retries follow their variables

## Outcome

Connecting, waiting and calling follow the timeout, batch, wait-before-input, retry and discovery-cache variables of the reference, and a refused connection is retried on the recorded schedule. Demo path: set `MCP_TIMEOUT` to a short value and start a print run against a slow server.

## Why

Ryuzi reads none of the 19 variables of R12: its start-up deadline is the fixed `START_LIMIT` of 30 seconds in `crates/ryuzi-engine/src/adapters/output/mcp.rs`, and its retry schedule is fixed. The retry schedule is already compared with `tests/fixtures/protocols/mcp-http-refused-retries-print.json` by `apps/cli/tests/mcp_http.rs::mcp_http_refused_retries_print`. Three more points belong here:

- An entry's `timeout` below 1000 ms is ignored, and `MCP_TOOL_TIMEOUT` holds in its place (`chunk-ct0ywn12.js`: "Values below 1000ms are ignored"). Ryuzi uses every positive number.
- 2.1.345: "long calls to local MCP servers timing out when your computer wakes from sleep". The strings of 2.1.358 name the rule: `a late watchdog tick; the idle limit starts anew`. Ryuzi's limits are points in time (`Instant`), which run on while a Windows machine sleeps.
- `CLAUDE_CODE_MCP_START_AFTER_RESUME_LOAD` stands only in the strings of 2.1.358, without a text that says what it does.

Spec: f11-peer-and-control-protocols R12.

## Interfaces

Consumes (exists at this ticket's base):
- The start-up deadline, the call timeout of an entry's `timeout`, the retry schedule and their tests in `apps/cli/tests/mcp_http.rs` and `apps/cli/tests/terminal_mcp.rs` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of these variables is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, each with a value that takes effect and, for a numeric one, a value that is not a positive whole number. The timeouts: `MCP_TIMEOUT`, `MCP_CONNECT_TIMEOUT_MS`, `MCP_TOOL_TIMEOUT`, `CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT`. The batches: `MCP_SERVER_CONNECTION_BATCH_SIZE`, `MCP_REMOTE_SERVER_CONNECTION_BATCH_SIZE`. The waits before input: `CLAUDE_CODE_MCP_ALWAYS_LOAD_JOIN_BEFORE_INPUT`, `CLAUDE_CODE_MCP_PREWAIT_SERVERS`, `CLAUDE_CODE_MCP_PREWAIT_SERVERS_MS`, `CLAUDE_CODE_MCP_PREWAIT_SERVERS_MS_BY_NAME`, `CLAUDE_CODE_MCP_STARTUP_WAIT_MS`, `MCP_CONNECTION_NONBLOCKING`. The retry: `CLAUDE_CODE_MCP_NO_REDIAL_AFTER_POLICY_REFUSAL`. The start: `CLAUDE_CODE_MCP_START_AFTER_RESUME_LOAD`, with a Session that is resumed and a slow server. The discovery: `MCP_PROTOCOL_NEGOTIATION`, `MCP_DISCOVERY_CACHE`, `MCP_DISCOVERY_CACHE_TTL_S`, `MCP_DISCOVERY_CACHE_MAX_STALE_S`, `MCP_DISCOVERY_CACHE_STRIKES`. The entry fields are recorded too: `timeout` with 500, 999 and 1000, with and without `MCP_TOOL_TIMEOUT`, `request_timeout_ms`, and `discoveryCache` `false`. The servers are probes of the harness on loopback, slow where a case needs it. A variable whose effect the harness cannot make observable is named in the pull request with the reason. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded variable set to a value that takes effect, then Ryuzi's behaviour equals the recording of it. The tests set the Ryuzi names, as ADR 0004 maps them: a `CLAUDE_CODE_MCP_<X>` variable is read as `RYUZI_MCP_<X>`, and a variable named `MCP_...` keeps its name; Ryuzi reads no `CLAUDE_*` variable. Verify: a test at AS5 for each variable compares its fixture.
- [ ] AC3 Given a numeric variable set to a value that is not a positive whole number, then Ryuzi does what the recording of it shows. Verify: a test at AS5 for each numeric variable compares its fixture.
- [ ] AC4 The ledger row of R12 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. A variable named in the pull request as not observable stays in the row's gap, and the row stays `partial`. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC5 Given an entry whose `timeout` is below 1000, then it is ignored and the limit of `MCP_TOOL_TIMEOUT` or the default holds, and given `request_timeout_ms` or `discoveryCache`, then the client does what the recording shows. Verify: a test at AS5 compares the fixture.
- [ ] AC6 Given a machine that slept for an hour while a call to a local server ran, then the call goes on and gets its answer: the idle limit starts anew and the time asleep counts for no limit. Nothing can record this in the harness, so the changelog and the strings are the source. Verify: a unit test whose clock jumps by an hour between two looks of the wait.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes. The existing tests `mcp_http_refused_retries_print`, `timeout_cancels_in_the_same_session` (a call that never answers ends at its timeout and is cancelled in the same session) and `mcp_stalled_lists_share_deadline` guard the current behaviour and are not edited; `cargo test --test mcp_http` still passes, and so does `tools/test/test.ps1 --test terminal_mcp -- --ignored` (pseudo-console lane).

## Scope

Owns: mcp/timeouts.
Touches shared: none.
Out of scope: the Escape cancel of a slow call (the ticket of R18), reading and keeping an entry's fields (03), a call while a question of its server is open (60), and the description cap and `CLAUDE_CODE_MCP_TOOL_DISCOVERY` of R17 (the ticket of R17).

## Open questions

None.
