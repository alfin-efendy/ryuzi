---
id: f11-peer-and-control-protocols/04
type: story
title: "Plugin servers are listed in the order the reference lists them"
status: ready-for-agent
blocked_by: []
covers: [R3]
areas: [mcp/scopes]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Plugin servers are listed in the order the reference lists them

## Outcome

In print mode, `mcp_servers` of `system/init` lists the servers of every source in the order the reference lists them, with a plugin's servers before the user scope. In the shell, a name declared in more than one scope starts from the scope that wins. Demo path: start a print run with a plugin, a user, a project, a local and a command-line server and read `mcp_servers` in `system/init`.

## Why

Plugin servers are listed last where the reference's merge lists them before the user scope, and the precedence in the shell is read from the code and not measured (`research/register.md`, "Tool server scopes and permissions"). Spec: f11-peer-and-control-protocols R3.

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

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records. AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen. The tests of `apps/cli/tests/common/mcp_plugin.rs` are a module of the `tool_loop` test target.

## Scope

Owns: mcp/scopes.
Touches shared: none.
Out of scope: the project approval question (the ticket of R4), what a plugin declares (F10), and the order of the deferred-tools list across servers (a known item of `research/register.md`, "Deferred-tools order across servers").

## Open questions

None.
