---
id: f11-peer-and-control-protocols/15
type: story
title: "Server tools keep the description cap and the discovery variables"
status: ready-for-agent
blocked_by: []
covers: [R17]
areas: [mcp/tool-offer]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: Server tools keep the description cap and the discovery variables

## Outcome

A server's tools are offered as `mcp__<server>__<tool>` with the description length cap, the variables `RYUZI_MAX_MCP_DESCRIPTION_LENGTH`, `RYUZI_MCP_TOOL_DISCOVERY` and `RYUZI_TERMINAL_MCP_TOOLS` act as recorded, and two tools whose full names collide are offered as the reference offers them. Demo path: connect a peer whose tool description is longer than the cap and read the offered tool, then connect two peers whose tool names collide and read the offered tools.

## Why

Ryuzi has no description length cap and none of the three variables. It also skips the second of two tools with the same full name and writes a notice on stderr (`crates/ryuzi-engine/src/adapters/output/mcp.rs`, "is not offered ... is already a tool of"); the reference's behaviour is not recorded, and spec decision D9 treats Ryuzi's refusal as a gap. Spec: f11-peer-and-control-protocols R17.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The recordings set the reference's variables, `CLAUDE_CODE_MAX_MCP_DESCRIPTION_LENGTH`, `CLAUDE_CODE_MCP_TOOL_DISCOVERY` and `CLAUDE_CODE_TERMINAL_MCP_TOOLS`. The cases are (a) a tool description just under, at and just over the default cap, once offered directly (tool search off) and once deferred behind tool search; (b) the cap variable set to a smaller and a larger value; (c) two servers whose tool names give the same full name (`a` with the tool `b__c`, and `a__b` with the tool `c`) and two tools of one server that give the same full name after the name rewrite (`x(y)` and `x_y_`); (d) the discovery variable on and off, with the client capabilities in `server/discover` and `initialize` and the tools offered; (e) the terminal-tools variable naming a server tool that the Model calls, with the requests that follow. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a description above the default cap, then the offered description is cut at the recorded length, and a description at or under the cap is whole. Verify: a test at AS5 compares the fixture of (a).
- [ ] AC3 Given `RYUZI_MAX_MCP_DESCRIPTION_LENGTH`, then the cap follows it as recorded in (b), and a run that sets `CLAUDE_CODE_MAX_MCP_DESCRIPTION_LENGTH` instead gets the default cap, because Ryuzi never reads a `CLAUDE_` name (ADR 0004). Verify: a test at AS5 compares the fixture of (b) and checks the second run.
- [ ] AC4 Given the two collisions of (c), then the started servers, the offered tool names and stderr equal the recording. Verify: a test at AS5 compares the fixture.
- [ ] AC5 The tests that assert Ryuzi's own collision refusal, `collision_on_stderr` and `rewritten_collision` in `apps/cli/tests/common/mcp.rs`, `mcp_collision_in_transcript` in `apps/cli/tests/terminal_mcp.rs` and the unit test around `Scratch::new("mcp-collision")` in `crates/ryuzi-engine/src/adapters/output/mcp/stdio.rs`, are replaced by the cases of AC4. Verify: no test of those four asserts a refusal that the recording does not show, and `cargo test --test tool_loop mcp::` passes, and `cargo test --test terminal_mcp -- --ignored` passes in the pseudo-console lane (`mcp_collision_in_transcript` is an ignored test there).
- [ ] AC6 Given `RYUZI_MCP_TOOL_DISCOVERY` on and off, then the client capabilities Ryuzi sends and the tools it offers equal the recording of (d), with the identity substitutions of ADR 0037. Verify: a test at AS5 compares the fixture.
- [ ] AC7 Given `RYUZI_TERMINAL_MCP_TOOLS` naming a tool whose call succeeded, then the requests that follow equal the recording of (e). Verify: a test at AS5 compares the fixture.
- [ ] AC8 The ledger row of R17 in `ledger.md` names the new tests as proof, and its gap loses the cap, the variables and the collisions. What is left of it is the work of tickets 04 and 53. When nothing is left of the gap, the state is `delivered`. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests it receives and the records Ryuzi writes. The tests of `apps/cli/tests/common/mcp.rs` are a module of the `tool_loop` test target, so they run with `cargo test --test tool_loop mcp::`. The tests that pass today for offered names and deferred tools (`rewritten_offers`, `server_tools_offered_when_tool_search_disallowed`, `scope_server_tools_are_offered_and_called_in_the_turn`) guard what is built.

## Scope

Owns: mcp/tool-offer.
Touches shared: none.
Out of scope: the marks by which an entry or a tool asks to be always offered (53), the order of the deferred tools (04), the tool search tool itself (F08), and the refusal of a plugin server whose name gives the same prefix as another server (F10): `prefix_collision`, `failed_server_still_blocks_a_prefix_collision` and `plugin_name_collision` in `apps/cli/tests/common/mcp_plugin.rs` are not edited here.

## Hints (may be stale)

- The reference reads the cap in `bme()` of `chunk-apeq4vjx.js`: 4096 characters, and 16384 once the model loads a deferred tool (`lys` and `dys` in `chunk-qkz7sys5.js`). The discovery variable is read in `e3s` of `chunk-jqfj04ak.js`, where it sets the capability `extensions` member (`com.anthropic/tool-search`). The terminal-tools variable is read in `chunk-16rys376.js`. The recordings decide all three.

## Open questions

None.
