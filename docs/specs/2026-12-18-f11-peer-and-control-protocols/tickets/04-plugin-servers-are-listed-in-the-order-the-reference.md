---
id: f11-peer-and-control-protocols/04
type: story
title: "Plugin servers are listed in the order the reference lists them"
status: ready-for-agent
blocked_by: []
covers: [R3, R17]
areas: [mcp/scopes]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Plugin servers are listed in the order the reference lists them

## Outcome

In print mode, `mcp_servers` of `system/init` lists the servers of every source in the order the reference lists them, with a plugin's servers before the user scope. In the shell, a name declared in more than one scope starts from the scope that wins. The deferred tools of several servers stand in the reference's order, and a server saved for a folder is found whatever the case of its drive letter. Demo path: start a print run with a plugin, a user, a project, a local and a command-line server and read `mcp_servers` in `system/init`.

## Why

Plugin servers are listed last where the reference's merge lists them before the user scope, and the precedence in the shell is read from the code and not measured (`research/register.md`, "Tool server scopes and permissions"). Two more points of the same lists have no owner:

- The reference lists the deferred tools alphabetically across servers, in the order of the `mcp__` entries of `system/init`. Ryuzi lists them server by server, and its tests sort the lines before they compare (`research/register.md`, "Deferred-tools order across servers").
- 2.1.346: "Windows: Fixed MCP servers added in a terminal missing in VS Code for the same folder, and the other way round". Ryuzi has this fault: `project_key` in `crates/ryuzi-engine/src/adapters/output/profile.rs` only turns `\` into `/`, so `d:/x` and `D:/x` are two projects with two local scopes, two trust records and two sets of answers.

Spec: f11-peer-and-control-protocols R3 and R17.

## Interfaces

Consumes (exists at this ticket's base):
- The servers of a directory plugin (`--plugin-dir`, named `plugin:<plugin>:<server>`) and the user, project, local and command-line scopes, with the order and the same-name rules of `apps/cli/tests/print/mcp_scopes.rs` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for these cases is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. In print mode: one plugin server (`--plugin-dir`) with one server in each of the user, project, local and command-line scopes, all with different names; and one name declared in both the local scope and `--mcp-config`. In the shell: one name declared in both the project and local scopes, and one declared in both the project and user scopes. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a plugin, a user, a project, a local and a command-line server, when a print run starts, then `mcp_servers` lists them in the recorded order. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given one name declared in the local scope and `--mcp-config`, then the winner and its place in the list are those of the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC4 Given one name declared in the project and local scopes, and another in the project and user scopes, when the shell starts, then the declaration that starts is the one the recording shows. R3 gives the expected winners: local over project, and project over user. Verify: a test at AS2 compares the fixtures.
- [ ] AC5 The test `apps/cli/tests/common/mcp_plugin.rs::plugin_and_file_order_after_project_and_dynamic`, which pins the current order, is replaced by AC2. Verify: the test is gone and `cargo test --test tool_loop mcp::` passes.
- [ ] AC6 The ledger row of R3 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC7 Given tools of several servers behind tool search, then the list of deferred tools has the order of `sc-order` in `research/register.md`, alphabetical across servers, in print mode and in the shell. Verify: the tests that sort the lines before they compare them no longer do, `cargo test --test tool_loop mcp::` passes, and the ledger row of R17 loses the order from its gap.
- [ ] AC8 Given a server saved in the local scope from `D:\x`, when Ryuzi starts in `d:\x`, then the server starts, and the trust and the `.mcp.json` answers of the folder hold too. An entry of the state file that an earlier start wrote with the small letter is still read, and no entry is lost. On a platform without drive letters the key does not change. Verify: a unit test of `project_key`, and a test at AS1 that starts Ryuzi with each spelling.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records. AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen. The tests of `apps/cli/tests/common/mcp_plugin.rs` are a module of the `tool_loop` test target.

## Scope

Owns: mcp/scopes.
Touches shared: the key of a folder in Ryuzi's state file (`project_key`), which trust and the import answers of F09 and F07 read too.
Out of scope: the project approval question (the ticket of R4) and what a plugin declares (F10).

## Open questions

None.
