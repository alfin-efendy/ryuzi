---
id: f11-peer-and-control-protocols/05
type: story
title: "One dialog asks about several waiting project servers"
status: ready-for-agent
blocked_by: []
covers: [R4]
areas: [mcp/project-approval]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: One dialog asks about several waiting project servers

## Outcome

The shell asks about several new `.mcp.json` servers in one multi-select dialog, as the reference does, and records the choices in the settings keys. Demo path: open a trusted workspace with two new `.mcp.json` servers and answer the dialog.

## Why

The reference asks about several waiting servers in one multi-select dialog; Ryuzi asks once per server. Spec: f11-peer-and-control-protocols R4.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the multi-select dialog for two or more waiting project servers is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given two or more new `.mcp.json` servers in a trusted workspace, when the shell starts, then one multi-select dialog lists them and its keys act as recorded. Verify: a test at AS2 replays the recording.
- [ ] AC3 Given the answers, then `enabledMcpjsonServers` and `disabledMcpjsonServers` hold them as recorded. Verify: a test at AS2 reads the settings file after the dialog.
- [ ] AC4 The single-server cases (`tests/terminal_mcp.rs::project_mcp_yes_use_replays_recording`, `tests/terminal_mcp.rs::project_mcp_two_new_servers_rejected_replays_recording`) still pass or are replaced by recordings of the dialog. Verify: `cargo test --test terminal_mcp` passes.
- [ ] AC5 The ledger row of R4 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen.

## Scope

Owns: mcp/project-approval.
Touches shared: none.
Out of scope: `mcp reset-project-choices` (the ticket of R29) and the trust gate of print mode (delivered, R5).

## Open questions

None.
